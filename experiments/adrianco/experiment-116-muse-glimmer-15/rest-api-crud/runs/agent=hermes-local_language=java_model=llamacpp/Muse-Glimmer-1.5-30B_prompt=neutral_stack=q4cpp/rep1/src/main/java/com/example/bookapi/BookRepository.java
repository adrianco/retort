package com.example.bookapi;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.jdbc.support.GeneratedKeyHolder;
import org.springframework.jdbc.support.KeyHolder;
import org.springframework.stereotype.Repository;

import java.sql.PreparedStatement;
import java.util.List;
import java.util.Optional;

@Repository
public class BookRepository {

    private static final RowMapper<Book> MAPPER = (rs, rowNum) -> new Book(
            rs.getLong("id"),
            rs.getString("title"),
            rs.getString("author"),
            (Integer) rs.getObject("year"),
            rs.getString("isbn")
    );

    private final JdbcTemplate jdbc;

    public BookRepository(JdbcTemplate jdbc) {
        this.jdbc = jdbc;
    }

    public List<Book> findAll() {
        return jdbc.query("SELECT id, title, author, year, isbn FROM books ORDER BY id", MAPPER);
    }

    public List<Book> findByAuthorContaining(String author) {
        // Case-insensitive substring match.
        return jdbc.query(
                "SELECT id, title, author, year, isbn FROM books "
                        + "WHERE LOWER(author) LIKE LOWER(?) ORDER BY id",
                MAPPER, "%" + author + "%");
    }

    public Optional<Book> findById(long id) {
        List<Book> rows = jdbc.query(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?",
                MAPPER, id);
        return rows.stream().findFirst();
    }

    public Book insert(BookRequest req) {
        KeyHolder keyHolder = new GeneratedKeyHolder();
        jdbc.update(connection -> {
            PreparedStatement ps = connection.prepareStatement(
                    "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                    PreparedStatement.RETURN_GENERATED_KEYS);
            ps.setString(1, req.title().trim());
            ps.setString(2, req.author().trim());
            if (req.year() == null) ps.setNull(3, java.sql.Types.INTEGER);
            else ps.setInt(3, req.year());
            ps.setString(4, req.isbn());
            return ps;
        }, keyHolder);
        long id = keyHolder.getKey().longValue();
        return Book.fromRequest(id, req);
    }

    public boolean update(long id, BookRequest req) {
        int rows = jdbc.update(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                req.title().trim(), req.author().trim(), req.year(), req.isbn(), id);
        return rows > 0;
    }

    public boolean deleteById(long id) {
        return jdbc.update("DELETE FROM books WHERE id = ?", id) > 0;
    }
}
