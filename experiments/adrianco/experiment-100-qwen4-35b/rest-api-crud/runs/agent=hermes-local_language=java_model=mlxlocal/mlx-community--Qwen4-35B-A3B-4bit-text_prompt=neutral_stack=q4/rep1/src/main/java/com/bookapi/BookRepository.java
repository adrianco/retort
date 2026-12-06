package com.bookapi;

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
 * Data access layer for books using SQLite.
 */
public class BookRepository {
    private final String dbUrl;

    public BookRepository(String dbUrl) {
        this.dbUrl = dbUrl;
    }

    protected Connection getConnection() throws SQLException {
        return DriverManager.getConnection(dbUrl);
    }

    /**
     * Initialize the database schema.
     */
    public void initSchema() {
        String sql = "CREATE TABLE IF NOT EXISTS books (" +
                     "id INTEGER PRIMARY KEY AUTOINCREMENT, " +
                     "title TEXT NOT NULL, " +
                     "author TEXT NOT NULL, " +
                     "year INTEGER, " +
                     "isbn TEXT UNIQUE" +
                     ")";
        
        try (Connection conn = getConnection();
             Statement stmt = conn.createStatement()) {
            stmt.execute(sql);
        } catch (SQLException e) {
            throw new RuntimeException("Failed to initialize schema", e);
        }
    }

    /**
     * Create a new book.
     */
    public Book create(Book book) {
        String sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)";
        
        try (Connection conn = getConnection();
             PreparedStatement stmt = conn.prepareStatement(sql, Statement.RETURN_GENERATED_KEYS)) {
            
            stmt.setString(1, book.getTitle());
            stmt.setString(2, book.getAuthor());
            if (book.getYear() != null) {
                stmt.setInt(3, book.getYear());
            } else {
                stmt.setNull(3, java.sql.Types.INTEGER);
            }
            stmt.setString(4, book.getIsbn());
            
            int affectedRows = stmt.executeUpdate();
            if (affectedRows == 0) {
                throw new RuntimeException("Creating book failed, no rows affected.");
            }
            
            try (ResultSet generatedKeys = stmt.getGeneratedKeys()) {
                if (generatedKeys.next()) {
                    return findById(generatedKeys.getLong(1)).orElse(null);
                } else {
                    throw new RuntimeException("Creating book failed, no ID obtained.");
                }
            }
        } catch (SQLException e) {
            if (e.getMessage().contains("UNIQUE constraint failed")) {
                throw new RuntimeException("ISBN already exists: " + book.getIsbn(), e);
            }
            throw new RuntimeException("Database error creating book", e);
        }
    }

    /**
     * Find a book by its ID.
     */
    public Optional<Book> findById(Long id) {
        String sql = "SELECT * FROM books WHERE id = ?";
        
        try (Connection conn = getConnection();
             PreparedStatement stmt = conn.prepareStatement(sql)) {
            
            stmt.setLong(1, id);
            
            try (ResultSet rs = stmt.executeQuery()) {
                if (rs.next()) {
                    return Optional.of(mapRowToBook(rs));
                }
                return Optional.empty();
            }
        } catch (SQLException e) {
            throw new RuntimeException("Database error finding book by id", e);
        }
    }

    /**
     * Find all books, optionally filtered by author.
     */
    public List<Book> findAll(String authorFilter) {
        String sql = "SELECT * FROM books";
        List<Book> books = new ArrayList<>();
        
        try (Connection conn = getConnection();
             PreparedStatement stmt = conn.prepareStatement(sql)) {
            
            try (ResultSet rs = stmt.executeQuery()) {
                while (rs.next()) {
                    Book book = mapRowToBook(rs);
                    if (authorFilter == null || authorFilter.isEmpty() || 
                        book.getAuthor().toLowerCase().contains(authorFilter.toLowerCase())) {
                        books.add(book);
                    }
                }
            }
            
            return books;
        } catch (SQLException e) {
            throw new RuntimeException("Database error finding books", e);
        }
    }

    /**
     * Update an existing book.
     */
    public Book update(Long id, Book book) {
        String sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?";
        
        try (Connection conn = getConnection();
             PreparedStatement stmt = conn.prepareStatement(sql)) {
            
            stmt.setString(1, book.getTitle());
            stmt.setString(2, book.getAuthor());
            if (book.getYear() != null) {
                stmt.setInt(3, book.getYear());
            } else {
                stmt.setNull(3, java.sql.Types.INTEGER);
            }
            stmt.setString(4, book.getIsbn());
            stmt.setLong(5, id);
            
            int affectedRows = stmt.executeUpdate();
            if (affectedRows == 0) {
                return null; // Book not found
            }
            
            return findById(id).orElse(null);
        } catch (SQLException e) {
            if (e.getMessage().contains("UNIQUE constraint failed")) {
                throw new RuntimeException("ISBN already exists: " + book.getIsbn(), e);
            }
            throw new RuntimeException("Database error updating book", e);
        }
    }

    /**
     * Delete a book by ID.
     */
    public boolean delete(Long id) {
        String sql = "DELETE FROM books WHERE id = ?";
        
        try (Connection conn = getConnection();
             PreparedStatement stmt = conn.prepareStatement(sql)) {
            
            stmt.setLong(1, id);
            
            int affectedRows = stmt.executeUpdate();
            return affectedRows > 0;
        } catch (SQLException e) {
            throw new RuntimeException("Database error deleting book", e);
        }
    }

    /**
     * Map a database row to a Book object.
     */
    private Book mapRowToBook(ResultSet rs) throws SQLException {
        Book book = new Book();
        book.setId(rs.getLong("id"));
        book.setTitle(rs.getString("title"));
        book.setAuthor(rs.getString("author"));
        book.setYear(rs.getInt("year"));
        book.setIsbn(rs.getString("isbn"));
        return book;
    }
}