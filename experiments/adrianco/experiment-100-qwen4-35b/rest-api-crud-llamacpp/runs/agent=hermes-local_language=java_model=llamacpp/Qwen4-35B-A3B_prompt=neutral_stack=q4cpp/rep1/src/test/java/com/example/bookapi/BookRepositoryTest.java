package com.example.bookapi;

import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.sql.SQLException;
import java.util.List;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * Unit tests for the SQLite data layer, each running against a fresh
 * in-memory database.
 */
class BookRepositoryTest {

    private BookRepository repository;

    @BeforeEach
    void openFreshInMemoryDatabase() throws SQLException {
        repository = new BookRepository("jdbc:sqlite::memory:");
    }

    @AfterEach
    void closeDatabase() throws SQLException {
        repository.close();
    }

    @Test
    void createAssignsIncrementingIdsAndStoresAllFields() {
        Book created = repository.create(new Book(null, "Dune", "Frank Herbert", 1965, "978-0441013593"));

        assertEquals(1L, created.id().longValue());
        assertEquals("Dune", created.title());
        assertEquals("Frank Herbert", created.author());
        assertEquals(1965, created.year().intValue());
        assertEquals("978-0441013593", created.isbn());

        Book second = repository.create(new Book(null, "Neuromancer", "William Gibson", 1988, null));
        assertEquals(2L, second.id().longValue());
        assertNull(second.isbn());
    }

    @Test
    void findAllReturnsBooksOrderedById() {
        repository.create(new Book(null, "Dune", "Frank Herbert", 1965, null));
        repository.create(new Book(null, "Neuromancer", "William Gibson", 1988, null));

        List<Book> books = repository.findAll();

        assertEquals(2, books.size());
        assertEquals("Dune", books.get(0).title());
        assertEquals("Neuromancer", books.get(1).title());
    }

    @Test
    void findByAuthorMatchesCaseInsensitively() {
        repository.create(new Book(null, "Dune", "Frank Herbert", 1965, null));
        repository.create(new Book(null, "Neuromancer", "William Gibson", 1988, null));

        List<Book> herbert = repository.findByAuthor("frank herbert");
        assertEquals(1, herbert.size());
        assertEquals("Dune", herbert.get(0).title());

        assertTrue(repository.findByAuthor("nobody").isEmpty());
    }

    @Test
    void findByIdReturnsEmptyForUnknownId() {
        assertTrue(repository.findById(42L).isEmpty());
    }

    @Test
    void updateReplacesFieldsAndReportsUnknownBook() {
        repository.create(new Book(null, "Dune", "Frank Herbert", 1965, null));

        boolean updated = repository.update(1L,
                new Book(null, "Dune Messiah", "Frank Herbert", 1969, "978-0441172719"));
        assertTrue(updated);

        Book reloaded = repository.findById(1L).orElseThrow();
        assertEquals("Dune Messiah", reloaded.title());
        assertEquals(1969, reloaded.year().intValue());
        assertEquals("978-0441172719", reloaded.isbn());

        assertFalse(repository.update(99L, new Book(null, "Ghost", "Nobody", null, null)));
    }

    @Test
    void deleteRemovesBookAndReportsUnknownBook() {
        repository.create(new Book(null, "Dune", "Frank Herbert", 1965, null));

        assertTrue(repository.delete(1L));
        assertTrue(repository.findById(1L).isEmpty());
        assertFalse(repository.delete(1L));
    }
}