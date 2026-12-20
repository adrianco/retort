package com.example.bookapi;

/** A stored book, as returned in JSON responses. */
public record Book(
        long id,
        String title,
        String author,
        Integer year,
        String isbn
) {
    public static Book fromRequest(long id, BookRequest req) {
        return new Book(id, req.title().trim(), req.author().trim(), req.year(), req.isbn());
    }
}
