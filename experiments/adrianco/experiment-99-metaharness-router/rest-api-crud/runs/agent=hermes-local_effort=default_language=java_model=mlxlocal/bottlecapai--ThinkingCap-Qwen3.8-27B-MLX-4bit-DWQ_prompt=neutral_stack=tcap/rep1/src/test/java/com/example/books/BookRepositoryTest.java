package com.example.books;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.datasource.DriverManagerDataSource;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;

import static org.junit.jupiter.api.Assertions.*;

/**
 * Unit tests for {@link BookRepository} against a throwaway SQLite file.
 */
class BookRepositoryTest {

    @TempDir
    Path tempDir;

    private JdbcTemplate jdbc;
    private BookRepository repository;

    @BeforeEach
    void setUp() throws Exception {
        String url = "jdbc:sqlite:" + tempDir.resolve("unit-books.db").toString();
        DriverManagerDataSource ds = new DriverManagerDataSource(url);
        ds.setDriverClassName("org.sqlite.JDBC");
        jdbc = new JdbcTemplate(ds);
        jdbc.execute(Files.readString(Path.of("src/main/resources/schema.sql")));
        repository = new BookRepository(jdbc);
    }

    @Test
    void createAssignsIdAndPersistsAllFields() {
        Book saved = repository.create(new Book.BookRequest("Title", "Author", 1999, "123-456"));
        assertNotNull(saved.id());
        assertTrue(saved.id() > 0);
        assertEquals(new Book(saved.id(), "Title", "Author", 1999, "123-456"),
                repository.findById(saved.id()).orElseThrow());
    }

    @Test
    void createAllowsNullYearAndIsbn() {
        Book saved = repository.create(new Book.BookRequest("Title", "Author", null, null));
        Optional<Book> found = repository.findById(saved.id());
        assertTrue(found.isPresent());
        assertNull(found.get().year());
        assertNull(found.get().isbn());
    }

    @Test
    void findAllReturnsAllAndFindByAuthorFilters() {
        repository.create(new Book.BookRequest("A", "One", null, null));
        repository.create(new Book.BookRequest("B", "Two", null, null));
        repository.create(new Book.BookRequest("C", "One", null, null));

        assertEquals(3, repository.findAll().size());
        List<Book> byOne = repository.findByAuthor("One");
        assertEquals(2, byOne.size());
        assertTrue(byOne.stream().allMatch(b -> b.author().equals("One")));
    }

    @Test
    void findByIdMissingReturnsEmpty() {
        assertTrue(repository.findById(424242L).isEmpty());
    }

    @Test
    void updateReplacesFieldsAndReportsMissingId() {
        Book saved = repository.create(new Book.BookRequest("Old", "Older", 1, "x"));
        assertTrue(repository.update(saved.id(), new Book.BookRequest("New", "Newer", 2, "y")));
        Book updated = repository.findById(saved.id()).orElseThrow();
        assertEquals("New", updated.title());
        assertEquals("Newer", updated.author());
        assertEquals(2, updated.year());
        assertEquals("y", updated.isbn());

        assertFalse(repository.update(999999L, new Book.BookRequest("N", "N", null, null)));
    }

    @Test
    void deleteByIdRemovesAndReportsMissingId() {
        Book saved = repository.create(new Book.BookRequest("T", "A", null, null));
        assertTrue(repository.deleteById(saved.id()));
        assertTrue(repository.findById(saved.id()).isEmpty());
        assertFalse(repository.deleteById(saved.id()));
    }
}
