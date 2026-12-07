package com.example.books;

/**
 * A book in the collection. {@code id} is {@code null} until the book has been persisted.
 * {@code year} and {@code isbn} are optional and may be {@code null}.
 */
public record Book(Long id, String title, String author, Integer year, String isbn) {

    /** Returns a copy of this book with the given id. */
    public Book withId(long newId) {
        return new Book(newId, title, author, year, isbn);
    }
}
