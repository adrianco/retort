package com.example.books;

import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

class BookRepositoryTest {

    private BookRepository repo;

    @BeforeEach
    void open() {
        repo = new BookRepository("jdbc:sqlite::memory:");
    }

    @AfterEach
    void close() {
        repo.close();
    }

    @Test
    void createAssignsIncreasingIds() {
        Book a = repo.create(new Book(null, "A", "X", null, null));
        Book b = repo.create(new Book(null, "B", "X", 2001, null));

        assertTrue(a.id() != null && b.id() != null);
        assertTrue(b.id() > a.id());
        assertEquals(2, repo.findAll(null).size());
    }

    @Test
    void optionalFieldsRoundTripAsNull() {
        Book saved = repo.create(new Book(null, "T", "A", null, null));

        Book loaded = repo.findById(saved.id()).orElseThrow();
        assertEquals(null, loaded.year());
        assertEquals(null, loaded.isbn());
    }

    @Test
    void updateReturnsEmptyForMissingBook() {
        assertFalse(repo.update(42, new Book(null, "T", "A", null, null)).isPresent());
    }

    @Test
    void deleteReportsWhetherBookExisted() {
        Book saved = repo.create(new Book(null, "T", "A", null, null));

        assertTrue(repo.delete(saved.id()));
        assertFalse(repo.delete(saved.id()));
    }

    @Test
    void dataPersistsAcrossConnectionsForFileDatabase(@org.junit.jupiter.api.io.TempDir java.nio.file.Path dir) {
        String url = "jdbc:sqlite:" + dir.resolve("books.db");
        long id;
        try (BookRepository first = new BookRepository(url)) {
            id = first.create(new Book(null, "Persisted", "Author", 1999, "0306406152")).id();
        }
        try (BookRepository second = new BookRepository(url)) {
            Book loaded = second.findById(id).orElseThrow();
            assertEquals("Persisted", loaded.title());
            assertEquals(1999, loaded.year());
            assertEquals("0306406152", loaded.isbn());
        }
    }
}
