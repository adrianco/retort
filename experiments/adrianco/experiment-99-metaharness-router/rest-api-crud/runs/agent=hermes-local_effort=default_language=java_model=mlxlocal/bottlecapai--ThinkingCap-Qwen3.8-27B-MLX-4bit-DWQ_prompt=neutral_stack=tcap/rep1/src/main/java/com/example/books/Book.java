package com.example.books;

/**
 * A book in the collection. {@code id} is assigned by the database on create.
 * {@code year} and {@code isbn} are optional.
 */
public record Book(Long id, String title, String author, Integer year, String isbn) {

    /**
     * Request body for create/update. {@code id} is ignored on create;
     * {@code title} and {@code author} are required.
     */
    public record BookRequest(String title, String author, Integer year, String isbn) {
    }
}
