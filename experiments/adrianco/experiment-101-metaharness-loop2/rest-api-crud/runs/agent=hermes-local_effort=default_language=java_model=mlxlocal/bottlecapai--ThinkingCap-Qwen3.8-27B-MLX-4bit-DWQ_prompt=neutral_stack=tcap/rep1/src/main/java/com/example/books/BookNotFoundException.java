package com.example.books;

/** Thrown when a book is not found (mapped to HTTP 404). */
public class BookNotFoundException extends RuntimeException {

    public BookNotFoundException(long id) {
        super("Book with id " + id + " not found");
    }
}
