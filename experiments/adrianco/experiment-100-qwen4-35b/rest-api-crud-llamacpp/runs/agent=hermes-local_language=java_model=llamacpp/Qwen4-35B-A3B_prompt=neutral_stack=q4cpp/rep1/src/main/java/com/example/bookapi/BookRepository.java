package com.example.bookapi;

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
 * SQLite-backed storage for the book collection.
 * <p>
 * A single JDBC connection is shared by all operations and every public
 * method is synchronized, which makes it safe to use from Jetty worker
 * threads while keeping the code simple. The {@code books} table is created
 * automatically if it does not exist, so both a file database and an
 * in-memory database ({@code jdbc:sqlite::memory:}) work out of the box.
 */
public class BookRepository {

    private static final String BOOK_COLUMNS = "id, title, author, year, isbn";

    private final Connection connection;

    public BookRepository(String jdbcUrl) throws SQLException {
        this.connection = DriverManager.getConnection(jdbcUrl);
        createSchemaIfNeeded();
    }

    private void createSchemaIfNeeded() throws SQLException {
        try (Statement statement = connection.createStatement()) {
            statement.executeUpdate("""
                    CREATE TABLE IF NOT EXISTS books (
                        id     INTEGER PRIMARY KEY AUTOINCREMENT,
                        title  TEXT NOT NULL,
                        author TEXT NOT NULL,
                        year   INTEGER,
                        isbn   TEXT
                    )
                    """);
        }
    }

    public synchronized Book create(Book book) {
        String sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)";
        try (PreparedStatement statement =
                     connection.prepareStatement(sql, Statement.RETURN_GENERATED_KEYS)) {
            bindBook(statement, 1, book);
            statement.executeUpdate();
            try (ResultSet keys = statement.getGeneratedKeys()) {
                if (keys.next()) {
                    return new Book(keys.getLong(1), book.title(), book.author(), book.year(), book.isbn());
                }
            }
            throw new StorageException("insert did not return a generated key", null);
        } catch (SQLException e) {
            throw new StorageException("failed to insert book", e);
        }
    }

    public synchronized List<Book> findAll() {
        return query("SELECT " + BOOK_COLUMNS + " FROM books ORDER BY id");
    }

    /** Case-insensitive exact match on the author name. */
    public synchronized List<Book> findByAuthor(String author) {
        return query("SELECT " + BOOK_COLUMNS + " FROM books WHERE LOWER(author) = LOWER(?) ORDER BY id",
                author);
    }

    public synchronized Optional<Book> findById(long id) {
        return query("SELECT " + BOOK_COLUMNS + " FROM books WHERE id = ?", id).stream().findFirst();
    }

    /** Replaces all mutable fields of the book with the given id. Returns false if no such book. */
    public synchronized boolean update(long id, Book book) {
        String sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?";
        try (PreparedStatement statement = connection.prepareStatement(sql)) {
            bindBook(statement, 1, book);
            statement.setLong(5, id);
            return statement.executeUpdate() == 1;
        } catch (SQLException e) {
            throw new StorageException("failed to update book " + id, e);
        }
    }

    public synchronized boolean delete(long id) {
        try (PreparedStatement statement = connection.prepareStatement("DELETE FROM books WHERE id = ?")) {
            statement.setLong(1, id);
            return statement.executeUpdate() == 1;
        } catch (SQLException e) {
            throw new StorageException("failed to delete book " + id, e);
        }
    }

    public synchronized void close() throws SQLException {
        connection.close();
    }

    private static void bindBook(PreparedStatement statement, int offset, Book book) throws SQLException {
        statement.setString(offset, book.title());
        statement.setString(offset + 1, book.author());
        if (book.year() == null) {
            statement.setNull(offset + 2, Types.INTEGER);
        } else {
            statement.setInt(offset + 2, book.year());
        }
        statement.setString(offset + 3, book.isbn());
    }

    private List<Book> query(String sql, Object... params) {
        try (PreparedStatement statement = connection.prepareStatement(sql)) {
            for (int i = 0; i < params.length; i++) {
                statement.setObject(i + 1, params[i]);
            }
            try (ResultSet resultSet = statement.executeQuery()) {
                List<Book> books = new ArrayList<>();
                while (resultSet.next()) {
                    books.add(mapRow(resultSet));
                }
                return books;
            }
        } catch (SQLException e) {
            throw new StorageException("failed to query books", e);
        }
    }

    private static Book mapRow(ResultSet resultSet) throws SQLException {
        int year = resultSet.getInt("year");
        Integer yearOrNull = resultSet.wasNull() ? null : year;
        return new Book(
                resultSet.getLong("id"),
                resultSet.getString("title"),
                resultSet.getString("author"),
                yearOrNull,
                resultSet.getString("isbn"));
    }
}