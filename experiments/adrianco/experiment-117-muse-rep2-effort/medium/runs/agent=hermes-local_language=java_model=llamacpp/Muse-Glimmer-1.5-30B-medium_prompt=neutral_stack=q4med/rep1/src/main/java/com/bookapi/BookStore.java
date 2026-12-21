package com.bookapi;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/**
 * SQLite-backed book storage. All operations are synchronized so a single
 * SQLite connection file is safe under the HttpServer's thread pool.
 */
public class BookStore implements AutoCloseable {

    private final String url;
    private Connection connection;

    public BookStore(Path dbPath) {
        if (dbPath.getParent() != null) {
            try {
                Files.createDirectories(dbPath.getParent());
            } catch (IOException e) {
                throw new RuntimeException("Cannot create database directory: " + dbPath.getParent(), e);
            }
        }
        this.url = "jdbc:sqlite:" + dbPath.toAbsolutePath();
        init();
    }

    private synchronized void init() {
        try {
            Class.forName("org.sqlite.JDBC");
            connection = DriverManager.getConnection(url);
            try (Statement stmt = connection.createStatement()) {
                stmt.execute("""
                        CREATE TABLE IF NOT EXISTS books (
                            id INTEGER PRIMARY KEY AUTOINCREMENT,
                            title TEXT NOT NULL,
                            author TEXT NOT NULL,
                            year INTEGER,
                            isbn TEXT
                        )""");
            }
        } catch (SQLException | ClassNotFoundException e) {
            throw new RuntimeException("Failed to initialize SQLite database at " + url, e);
        }
    }

    private static Book fromRow(ResultSet rs) throws SQLException {
        int yearValue = rs.getInt("year");
        Integer year = rs.wasNull() ? null : yearValue;
        return new Book(
                rs.getLong("id"),
                rs.getString("title"),
                rs.getString("author"),
                year,
                rs.getString("isbn"));
    }

    public synchronized Book create(String title, String author, Integer year, String isbn) {
        String sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)";
        try (PreparedStatement ps = connection.prepareStatement(sql, Statement.RETURN_GENERATED_KEYS)) {
            ps.setString(1, title);
            ps.setString(2, author);
            setNullableInt(ps, 3, year);
            ps.setString(4, isbn);
            ps.executeUpdate();
            try (ResultSet keys = ps.getGeneratedKeys()) {
                if (keys.next()) {
                    return new Book(keys.getLong(1), title, author, year, isbn);
                }
            }
            throw new SQLException("Insert did not return a generated key");
        } catch (SQLException e) {
            throw new RuntimeException("Failed to create book", e);
        }
    }

    /** Case-insensitive substring match on author; {@code null}/blank returns all. */
    public synchronized List<Book> list(String authorFilter) {
        String sql = "SELECT id, title, author, year, isbn FROM books";
        boolean filtering = authorFilter != null && !authorFilter.isBlank();
        if (filtering) {
            sql += " WHERE author LIKE ? ESCAPE '\\' COLLATE NOCASE";
        }
        sql += " ORDER BY id";
        List<Book> books = new ArrayList<>();
        try (PreparedStatement ps = connection.prepareStatement(sql)) {
            if (filtering) {
                String pattern = "%" + authorFilter.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%";
                ps.setString(1, pattern);
            }
            try (ResultSet rs = ps.executeQuery()) {
                while (rs.next()) {
                    books.add(fromRow(rs));
                }
            }
        } catch (SQLException e) {
            throw new RuntimeException("Failed to list books", e);
        }
        return books;
    }

    public synchronized Optional<Book> findById(long id) {
        try (PreparedStatement ps = connection.prepareStatement(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?")) {
            ps.setLong(1, id);
            try (ResultSet rs = ps.executeQuery()) {
                return rs.next() ? Optional.of(fromRow(rs)) : Optional.empty();
            }
        } catch (SQLException e) {
            throw new RuntimeException("Failed to find book " + id, e);
        }
    }

    /** Returns the updated book, or empty if no book with {@code id} exists. */
    public synchronized Optional<Book> update(long id, String title, String author, Integer year, String isbn) {
        String sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?";
        try (PreparedStatement ps = connection.prepareStatement(sql)) {
            ps.setString(1, title);
            ps.setString(2, author);
            setNullableInt(ps, 3, year);
            ps.setString(4, isbn);
            ps.setLong(5, id);
            if (ps.executeUpdate() == 0) {
                return Optional.empty();
            }
            return findById(id);
        } catch (SQLException e) {
            throw new RuntimeException("Failed to update book " + id, e);
        }
    }

    /** Returns true if a row was deleted. */
    public synchronized boolean delete(long id) {
        try (PreparedStatement ps = connection.prepareStatement("DELETE FROM books WHERE id = ?")) {
            ps.setLong(1, id);
            return ps.executeUpdate() > 0;
        } catch (SQLException e) {
            throw new RuntimeException("Failed to delete book " + id, e);
        }
    }

    private static void setNullableInt(PreparedStatement ps, int index, Integer value) throws SQLException {
        if (value == null) {
            ps.setNull(index, java.sql.Types.INTEGER);
        } else {
            ps.setInt(index, value);
        }
    }

    @Override
    public synchronized void close() {
        try {
            if (connection != null && !connection.isClosed()) {
                connection.close();
            }
        } catch (SQLException e) {
            throw new RuntimeException("Failed to close database", e);
        }
    }
}
