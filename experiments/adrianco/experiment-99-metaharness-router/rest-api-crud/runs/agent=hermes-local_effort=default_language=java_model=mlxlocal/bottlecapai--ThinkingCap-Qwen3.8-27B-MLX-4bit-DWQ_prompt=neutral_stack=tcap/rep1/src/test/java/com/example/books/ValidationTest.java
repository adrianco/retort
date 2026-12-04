package com.example.books;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.*;

/**
 * Unit tests for the controller's input-validation rules (title/author required).
 */
class ValidationTest {

    private static String validate(Book.BookRequest request) {
        return BookController.validateForTest(request);
    }

    @Test
    void validRequestPasses() {
        assertNull(validate(new Book.BookRequest("T", "A", null, null)));
        assertNull(validate(new Book.BookRequest("T", "A", 2020, "isbn")));
    }

    @Test
    void missingTitleFails() {
        assertEquals("title is required", validate(new Book.BookRequest(null, "A", null, null)));
    }

    @Test
    void blankTitleFails() {
        assertEquals("title is required", validate(new Book.BookRequest("   ", "A", null, null)));
    }

    @Test
    void missingAuthorFails() {
        assertEquals("author is required", validate(new Book.BookRequest("T", null, null, null)));
    }

    @Test
    void blankAuthorFails() {
        assertEquals("author is required", validate(new Book.BookRequest("T", "  ", null, null)));
    }

    @Test
    void nullRequestFails() {
        assertEquals("title is required", validate(null));
    }
}
