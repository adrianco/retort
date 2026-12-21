package com.bookapi;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;

import static org.junit.jupiter.api.Assertions.*;

class BookStoreTest {

    @Test
    void crudRoundTripPersistsToSQLiteFile(@TempDir Path dir) throws Exception {
        Path db = dir.resolve("store.db");
        Book created;
        try (BookStore store = new BookStore(db)) {
            created = store.create("Persisted", "Jane Author", 1999, "978-1-23");
            assertTrue(created.id() > 0);
            assertEquals(Optional.of(created), store.findById(created.id()));

            Optional<Book> updated = store.update(created.id(), "Persisted 2", "Jane Author", null, null);
            assertTrue(updated.isPresent());
            assertEquals("Persisted 2", updated.get().title());
            assertNull(updated.get().year());

            assertTrue(store.delete(created.id()));
            assertFalse(store.findById(created.id()).isPresent());
        }
        assertTrue(Files.exists(db));

        // Reopening the same file sees the deletion (data really hit disk).
        try (BookStore reopened = new BookStore(db)) {
            assertTrue(reopened.findById(created.id()).isEmpty());
            List<Book> all = reopened.list(null);
            assertEquals(0, all.size());
        }
    }

    @Test
    void authorFilterEscapesWildcards(@TempDir Path dir) {
        try (BookStore store = new BookStore(dir.resolve("filter.db"))) {
            store.create("A", "100% Legit Author", 2000, null);
            store.create("B", "Other Author", 2000, null);
            // A bare '%' in the filter must not act as a wildcard.
            assertEquals(1, store.list("100%").size());
            assertEquals(2, store.list("author").size());
            // A bare '%' matches only the author literally containing '%'.
            assertEquals(1, store.list("%").size());
        }
    }
}
