package com.example.books;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.jdbc.support.GeneratedKeyHolder;
import org.springframework.jdbc.support.KeyHolder;
import org.springframework.stereotype.Repository;

import java.sql.PreparedStatement;
import java.sql.Statement;
import java.util.List;
import java.util.Optional;

@Repository
public class BookRepository {

    private static final RowMapper<Book> ROW_MAPPER = (rs, rowNum) -> new Book(
            rs.getLong("id"),
            rs.getString("title"),
            rs.getString("author"),
            toNullableInt(rs.getObject("year")),
            rs.getString("isbn")
    );

    private final JdbcTemplate jdbc;

    public BookRepository(JdbcTemplate jdbc) {
        this.jdbc = jdbc;
    }

    public Book create(Book.BookRequest request) {
        KeyHolder keyHolder = new GeneratedKeyHolder();
        jdbc.update(connection -> {
            PreparedStatement ps = connection.prepareStatement(
                    "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                    Statement.RETURN_GENERATED_KEYS);
            ps.setString(1, request.title());
            ps.setString(2, request.author());
            setNullableInt(ps, 3, request.year());
            setNullableString(ps, 4, request.isbn());
            return ps;
        }, keyHolder);
        Number key = keyHolder.getKey();
        return new Book(key == null ? null : key.longValue(),
                request.title(), request.author(), request.year(), request.isbn());
    }

    public List<Book> findAll() {
        return jdbc.query("SELECT id, title, author, year, isbn FROM books ORDER BY id", ROW_MAPPER);
    }

    public List<Book> findByAuthor(String author) {
        return jdbc.query(
                "SELECT id, title, author, year, isbn FROM books WHERE author = ? ORDER BY id",
                ROW_MAPPER, author);
    }

    public Optional<Book> findById(Long id) {
        List<Book> rows = jdbc.query(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?", ROW_MAPPER, id);
        return rows.isEmpty() ? Optional.empty() : Optional.of(rows.get(0));
    }

    /**
     * Replaces the title/author/year/isbn of the book with the given id.
     *
     * @return true if a row was updated, false if no book has that id.
     */
    public boolean update(Long id, Book.BookRequest request) {
        int updated = jdbc.update(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                request.title(), request.author(),
                request.year(), request.isbn(), id);
        return updated > 0;
    }

    /**
     * @return true if a row was deleted, false if no book has that id.
     */
    public boolean deleteById(Long id) {
        return jdbc.update("DELETE FROM books WHERE id = ?", id) > 0;
    }

    private static void setNullableInt(PreparedStatement ps, int index, Integer value) throws java.sql.SQLException {
        if (value == null) {
            ps.setNull(index, java.sql.Types.INTEGER);
        } else {
            ps.setInt(index, value);
        }
    }

    private static void setNullableString(PreparedStatement ps, int index, String value) throws java.sql.SQLException {
        if (value == null) {
            ps.setNull(index, java.sql.Types.VARCHAR);
        } else {
            ps.setString(index, value);
        }
    }

    private static Integer toNullableInt(Object value) {
        return value == null ? null : ((Number) value).intValue();
    }
}
