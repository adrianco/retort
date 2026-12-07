package com.example.books;

import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.util.List;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

class BookRepositoryTest {

    private BookRepository repo;

    @BeforeEach
    void setUp() throws Exception {
        repo = new BookRepository("jdbc:sqlite::memory:");
    }

    @AfterEach
    void tearDown() throws Exception {
        repo.close();
    }

    @Test
    void createAssignsIdAndFindReturnsIt() throws Exception {
        Book created = repo.create(new Book(null, "Dune", "Frank Herbert", 1965, "9780441013593"));
        assertNotNull(created.id());

        Book found = repo.findById(created.id()).orElseThrow();
        assertEquals(new Book(created.id(), "Dune", "Frank Herbert", 1965, "9780441013593"), found);
    }

    @Test
    void optionalFieldsRoundTripAsNull() throws Exception {
        Book created = repo.create(new Book(null, "Untitled", "Anon", null, null));
        Book found = repo.findById(created.id()).orElseThrow();
        assertEquals(null, found.year());
        assertEquals(null, found.isbn());
    }

    @Test
    void findAllFiltersByAuthorCaseInsensitively() throws Exception {
        repo.create(new Book(null, "Dune", "Frank Herbert", 1965, null));
        repo.create(new Book(null, "Emma", "Jane Austen", 1815, null));
        repo.create(new Book(null, "Children of Dune", "frank herbert", 1976, null));

        assertEquals(3, repo.findAll(null).size());
        List<Book> herbert = repo.findAll("FRANK HERBERT");
        assertEquals(2, herbert.size());
        assertTrue(repo.findAll("Nobody").isEmpty());
    }

    @Test
    void updateAndDelete() throws Exception {
        Book b = repo.create(new Book(null, "Old", "Author", 2000, null));
        assertTrue(repo.update(b.id(), new Book(null, "New", "Author", 2001, "123")));
        assertEquals("New", repo.findById(b.id()).orElseThrow().title());

        assertTrue(repo.delete(b.id()));
        assertFalse(repo.delete(b.id()));
        assertFalse(repo.update(b.id(), new Book(null, "X", "Y", null, null)));
        assertTrue(repo.findById(b.id()).isEmpty());
    }

    @Test
    void pingSucceeds() {
        assertTrue(repo.ping());
    }
}
