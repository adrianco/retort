package com.example.books;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * Validates a decoded JSON body into a {@link Book}.
 * <ul>
 *   <li>{@code title} and {@code author}: required, non-blank strings</li>
 *   <li>{@code year}: optional integer between 0 and 9999</li>
 *   <li>{@code isbn}: optional string (null allowed)</li>
 * </ul>
 * Unknown fields are ignored.
 */
final class BookValidator {

    static final int MIN_YEAR = 0;
    static final int MAX_YEAR = 9999;

    private BookValidator() {
    }

    /**
     * @param body decoded JSON object
     * @param id   id to attach, or null for a new book
     * @throws BookServer.ApiException with status 400 listing every invalid field
     */
    static Book validate(Map<String, Object> body, Long id) {
        List<String> errors = new ArrayList<>();

        String title = stringField(body, "title", true, errors);
        String author = stringField(body, "author", true, errors);
        String isbn = stringField(body, "isbn", false, errors);
        Integer year = yearField(body, errors);

        if (!errors.isEmpty()) {
            throw new BookServer.ApiException(400, String.join("; ", errors));
        }
        return new Book(id, title, author, year, isbn);
    }

    private static String stringField(Map<String, Object> body, String name, boolean required,
                                      List<String> errors) {
        Object v = body.get(name);
        if (v == null) {
            if (required) {
                errors.add(name + " is required");
            }
            return null;
        }
        if (!(v instanceof String s)) {
            errors.add(name + " must be a string");
            return null;
        }
        if (required && s.isBlank()) {
            errors.add(name + " must not be blank");
            return null;
        }
        return s;
    }

    private static Integer yearField(Map<String, Object> body, List<String> errors) {
        Object v = body.get("year");
        if (v == null) {
            return null;
        }
        if (!(v instanceof Long l) || l < MIN_YEAR || l > MAX_YEAR) {
            errors.add("year must be an integer between " + MIN_YEAR + " and " + MAX_YEAR);
            return null;
        }
        return l.intValue();
    }
}
