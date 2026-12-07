package com.example.books;

import com.fasterxml.jackson.databind.JsonNode;

import java.time.Year;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/**
 * Validates and converts a JSON request body into a {@link Book}.
 *
 * <ul>
 *   <li>{@code title} and {@code author}: required, non-blank strings.</li>
 *   <li>{@code year}: optional integer between 1 and next year (inclusive).</li>
 *   <li>{@code isbn}: optional ISBN-10 or ISBN-13 (hyphens and spaces allowed, normalised away).</li>
 * </ul>
 */
public final class BookValidator {

    private static final Pattern ISBN_10 = Pattern.compile("^[0-9]{9}[0-9Xx]$");
    private static final Pattern ISBN_13 = Pattern.compile("^[0-9]{13}$");

    private BookValidator() {
    }

    /**
     * Parses and validates the given JSON object node.
     *
     * @throws ValidationException if any field is invalid
     */
    public static Book fromJson(JsonNode node) {
        List<String> errors = new ArrayList<>();

        if (node == null || !node.isObject()) {
            throw new ValidationException(List.of("request body must be a JSON object"));
        }

        String title = requiredText(node, "title", errors);
        String author = requiredText(node, "author", errors);
        Integer year = optionalYear(node, errors);
        String isbn = optionalIsbn(node, errors);

        if (!errors.isEmpty()) {
            throw new ValidationException(errors);
        }
        return new Book(null, title, author, year, isbn);
    }

    private static String requiredText(JsonNode node, String field, List<String> errors) {
        JsonNode value = node.get(field);
        if (value == null || value.isNull()) {
            errors.add(field + " is required");
            return null;
        }
        if (!value.isTextual()) {
            errors.add(field + " must be a string");
            return null;
        }
        String text = value.asText().trim();
        if (text.isEmpty()) {
            errors.add(field + " must not be blank");
            return null;
        }
        return text;
    }

    private static Integer optionalYear(JsonNode node, List<String> errors) {
        JsonNode value = node.get("year");
        if (value == null || value.isNull()) {
            return null;
        }
        if (!value.isIntegralNumber() || !value.canConvertToInt()) {
            errors.add("year must be an integer");
            return null;
        }
        int year = value.intValue();
        int maxYear = Year.now().getValue() + 1;
        if (year < 1 || year > maxYear) {
            errors.add("year must be between 1 and " + maxYear);
            return null;
        }
        return year;
    }

    private static String optionalIsbn(JsonNode node, List<String> errors) {
        JsonNode value = node.get("isbn");
        if (value == null || value.isNull()) {
            return null;
        }
        if (!value.isTextual()) {
            errors.add("isbn must be a string");
            return null;
        }
        String normalised = value.asText().replaceAll("[\\s-]", "");
        if (!ISBN_10.matcher(normalised).matches() && !ISBN_13.matcher(normalised).matches()) {
            errors.add("isbn must be a valid ISBN-10 or ISBN-13");
            return null;
        }
        return normalised.toUpperCase();
    }
}
