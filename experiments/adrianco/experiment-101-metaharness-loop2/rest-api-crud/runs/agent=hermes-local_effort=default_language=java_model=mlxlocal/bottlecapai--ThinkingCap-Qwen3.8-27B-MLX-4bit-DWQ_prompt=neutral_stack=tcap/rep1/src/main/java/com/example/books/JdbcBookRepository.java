package com.example.books;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.jdbc.support.GeneratedKeyHolder;
import org.springframework.jdbc.support.KeyHolder;
import org.springframework.stereotype.Repository;

import java.sql.PreparedStatement;
import java.sql.Statement;
import java.sql.Types;
import java.util.List;
import java.util.Optional;

/**
 * SQLite-backed implementation of {@link BookRepository} using Spring's JdbcTemplate.
 */
@Repository
public class JdbcBookRepository implements BookRepository {

    private static final RowMapper<Book> ROW_MAPPER = (rs, rowNum) -> new Book(
            rs.getLong("id"),
            rs.getString("title"),
            rs.getString("author"),
            (Integer) rs.getObject("year"),
            rs.getString("isbn"));

    private final JdbcTemplate jdbc;

    public JdbcBookRepository(JdbcTemplate jdbc) {
        this.jdbc = jdbc;
    }

    @Override
    public Book insert(Book book) {
        KeyHolder keyHolder = new GeneratedKeyHolder();
        jdbc.update(connection -> {
            PreparedStatement ps = connection.prepareStatement(
                    "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                    new String[]{"id"});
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
            return ps;
        }, keyHolder);

        Number key = keyHolder.getKey();
        long id = key != null ? key.longValue()
                : jdbc.queryForObject("SELECT last_insert_rowid()", Long.class);
        return new Book(id, book.title(), book.author(), book.year(), book.isbn());
    }

    @Override
    public List<Book> findAll() {
        return jdbc.query("SELECT * FROM books ORDER BY id", ROW_MAPPER);
    }

    @Override
    public List<Book> findByAuthor(String author) {
        return jdbc.query("SELECT * FROM books WHERE lower(author) = lower(?) ORDER BY id",
                ROW_MAPPER, author.trim());
    }

    @Override
    public Optional<Book> findById(long id) {
        return jdbc.query("SELECT * FROM books WHERE id = ?", ROW_MAPPER, id).stream().findFirst();
    }

    @Override
    public int update(Book book) {
        return jdbc.update(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                book.title(), book.author(), book.year(), book.isbn(), book.id());
    }

    @Override
    public int delete(long id) {
        return jdbc.update("DELETE FROM books WHERE id = ?", id);
    }
}
