package com.example.books;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import java.util.List;

/**
 * Business logic for the book collection.
 */
@Service
public class BookService {

    private final BookRepository repository;

    public BookService(BookRepository repository) {
        this.repository = repository;
    }

    @Transactional
    public Book create(BookRequest request) {
        validate(request);
        Book book = new Book(
                0,
                request.title().trim(),
                request.author().trim(),
                request.year(),
                trimToNull(request.isbn()));
        return repository.insert(book);
    }

    /** Lists all books, or only books by the given author when the filter is present. */
    public List<Book> findAll(String author) {
        if (author == null || author.isBlank()) {
            return repository.findAll();
        }
        return repository.findByAuthor(author.trim());
    }

    public Book findById(long id) {
        return repository.findById(id)
                .orElseThrow(() -> new BookNotFoundException(id));
    }

    @Transactional
    public Book update(long id, BookRequest request) {
        validate(request);
        Book updated = new Book(
                id,
                request.title().trim(),
                request.author().trim(),
                request.year(),
                trimToNull(request.isbn()));
        if (repository.update(updated) == 0) {
            throw new BookNotFoundException(id);
        }
        return updated;
    }

    @Transactional
    public void delete(long id) {
        if (repository.delete(id) == 0) {
            throw new BookNotFoundException(id);
        }
    }

    private void validate(BookRequest request) {
        if (request == null) {
            throw new ValidationException("Request body is required");
        }
        if (request.title() == null || request.title().isBlank()) {
            throw new ValidationException("title is required");
        }
        if (request.author() == null || request.author().isBlank()) {
            throw new ValidationException("author is required");
        }
    }

    private static String trimToNull(String value) {
        if (value == null) {
            return null;
        }
        String trimmed = value.trim();
        return trimmed.isEmpty() ? null : trimmed;
    }
}
