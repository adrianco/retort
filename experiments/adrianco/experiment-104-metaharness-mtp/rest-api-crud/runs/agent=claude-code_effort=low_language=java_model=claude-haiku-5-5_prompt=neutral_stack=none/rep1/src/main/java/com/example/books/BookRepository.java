package com.example.books;

import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.sql.Types;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/**
 * SQLite-backed storage for books. Access is serialized through a single
 * connection; methods are synchronized so the HTTP server may call them from
 * any thread.
 */
public final class BookRepository implements AutoCloseable {

    private final Connection connection;

    /**
     * @param jdbcUrl e.g. {@code jdbc:sqlite:books.db} or {@code jdbc:sqlite::memory:}
     */
    public BookRepository(String jdbcUrl) throws SQLException {
        this.connection = DriverManager.getConnection(jdbcUrl);
        try (Statement st = connection.createStatement()) {
            st.execute("""
                    CREATE TABLE IF NOT EXISTS books (
                        id     INTEGER PRIMARY KEY AUTOINCREMENT,
                        title  TEXT NOT NULL,
                        author TEXT NOT NULL,
                        year   INTEGER,
                        isbn   TEXT
                    )""");
        }
    }

    public synchronized Book create(Book book) throws SQLException {
        try (PreparedStatement ps = connection.prepareStatement(
                "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                Statement.RETURN_GENERATED_KEYS)) {
            bind(ps, book);
            ps.executeUpdate();
            try (ResultSet keys = ps.getGeneratedKeys()) {
                keys.next();
                return book.withId(keys.getLong(1));
            }
        }
    }

    public synchronized Optional<Book> findById(long id) throws SQLException {
        try (PreparedStatement ps = connection.prepareStatement(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?")) {
            ps.setLong(1, id);
            try (ResultSet rs = ps.executeQuery()) {
                return rs.next() ? Optional.of(map(rs)) : Optional.empty();
            }
        }
    }

    /** Lists all books, optionally filtered by author (case-insensitive exact match). */
    public synchronized List<Book> findAll(String author) throws SQLException {
        String sql = "SELECT id, title, author, year, isbn FROM books";
        if (author != null) {
            sql += " WHERE author = ? COLLATE NOCASE";
        }
        sql += " ORDER BY id";
        try (PreparedStatement ps = connection.prepareStatement(sql)) {
            if (author != null) {
                ps.setString(1, author);
            }
            try (ResultSet rs = ps.executeQuery()) {
                List<Book> result = new ArrayList<>();
                while (rs.next()) {
                    result.add(map(rs));
                }
                return result;
            }
        }
    }

    /** @return true if a book with the given id existed and was updated. */
    public synchronized boolean update(long id, Book book) throws SQLException {
        try (PreparedStatement ps = connection.prepareStatement(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")) {
            bind(ps, book);
            ps.setLong(5, id);
            return ps.executeUpdate() > 0;
        }
    }

    /** @return true if a book with the given id existed and was deleted. */
    public synchronized boolean delete(long id) throws SQLException {
        try (PreparedStatement ps = connection.prepareStatement("DELETE FROM books WHERE id = ?")) {
            ps.setLong(1, id);
            return ps.executeUpdate() > 0;
        }
    }

    /** Cheap liveness probe of the database connection. */
    public synchronized boolean ping() {
        try (Statement st = connection.createStatement()) {
            return st.execute("SELECT 1");
        } catch (SQLException e) {
            return false;
        }
    }

    @Override
    public synchronized void close() throws SQLException {
        connection.close();
    }

    private static void bind(PreparedStatement ps, Book book) throws SQLException {
        ps.setString(1, book.title());
        ps.setString(2, book.author());
        if (book.year() == null) {
            ps.setNull(3, Types.INTEGER);
        } else {
            ps.setInt(3, book.year());
        }
        if (book.isbn() == null) {
            ps.setNull(4, Types.VARCHAR);
        } else {
            ps.setString(4, book.isbn());
        }
    }

    private static Book map(ResultSet rs) throws SQLException {
        // wasNull() only reflects the most recent getXxx call, so read the nullable column first.
        int year = rs.getInt("year");
        Integer yearValue = rs.wasNull() ? null : year;
        return new Book(
                rs.getLong("id"),
                rs.getString("title"),
                rs.getString("author"),
                yearValue,
                rs.getString("isbn"));
    }
}
