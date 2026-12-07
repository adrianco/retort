package com.example.books;

import java.util.List;
import java.util.Optional;

/**
 * Persistence abstraction for books.
 */
public interface BookRepository {

    /** Inserts a new book and returns it with the generated id. */
    Book insert(Book book);

    /** Returns all books, ordered by id. */
    List<Book> findAll();

    /** Returns books whose author matches (case-insensitive), ordered by id. */
    List<Book> findByAuthor(String author);

    /** Returns the book with the given id, if present. */
    Optional<Book> findById(long id);

    /** Updates the book; returns the number of rows affected (0 or 1). */
    int update(Book book);

    /** Deletes the book with the given id; returns the number of rows affected (0 or 1). */
    int delete(long id);
}
