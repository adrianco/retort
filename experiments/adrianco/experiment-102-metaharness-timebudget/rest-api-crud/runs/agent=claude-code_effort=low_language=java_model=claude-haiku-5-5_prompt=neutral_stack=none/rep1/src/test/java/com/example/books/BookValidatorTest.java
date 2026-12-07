package com.example.books;

import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.Test;

import java.util.List;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

class BookValidatorTest {

    private static final ObjectMapper MAPPER = new ObjectMapper();

    @Test
    void trimsWhitespaceAndAcceptsMinimalBook() throws Exception {
        Book book = BookValidator.fromJson(MAPPER.readTree("{\"title\":\"  Emma  \",\"author\":\"Jane\"}"));

        assertEquals("Emma", book.title());
        assertEquals("Jane", book.author());
        assertNull(book.year());
        assertNull(book.isbn());
    }

    @Test
    void blankTitleIsRejected() throws Exception {
        ValidationException ex = assertThrows(ValidationException.class,
                () -> BookValidator.fromJson(MAPPER.readTree("{\"title\":\"   \",\"author\":\"Jane\"}")));
        assertEquals(List.of("title must not be blank"), ex.getErrors());
    }

    @Test
    void yearOutOfRangeIsRejected() throws Exception {
        ValidationException ex = assertThrows(ValidationException.class,
                () -> BookValidator.fromJson(MAPPER.readTree("{\"title\":\"T\",\"author\":\"A\",\"year\":0}")));
        assertEquals(1, ex.getErrors().size());
        assertTrue(ex.getErrors().get(0).startsWith("year must be between 1 and "));
    }

    @Test
    void nonObjectBodyIsRejected() throws Exception {
        assertThrows(ValidationException.class, () -> BookValidator.fromJson(MAPPER.readTree("[1,2]")));
    }

}
