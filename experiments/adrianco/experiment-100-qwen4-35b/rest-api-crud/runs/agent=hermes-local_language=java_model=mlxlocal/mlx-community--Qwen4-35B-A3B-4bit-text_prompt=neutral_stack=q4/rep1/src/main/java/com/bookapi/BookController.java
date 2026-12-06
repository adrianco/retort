package com.bookapi;

import io.javalin.http.Context;
import io.javalin.http.HttpStatus;
import java.util.List;

/**
 * REST controller for book endpoints.
 */
public class BookController {
    private final BookRepository repository;

    public BookController(BookRepository repository) {
        this.repository = repository;
    }

    /**
     * GET /books - List all books with optional author filter.
     */
    public void list(Context ctx) {
        String authorFilter = ctx.queryParam("author");
        List<Book> books = repository.findAll(authorFilter);
        ctx.status(HttpStatus.OK);
        ctx.json(books);
    }

    /**
     * GET /books/{id} - Get a single book by ID.
     */
    public void getById(Context ctx) {
        String idParam = ctx.pathParam("id");
        
        try {
            Long id = Long.parseLong(idParam);
            repository.findById(id).ifPresentOrElse(
                book -> {
                    ctx.status(HttpStatus.OK);
                    ctx.json(book);
                },
                () -> {
                    ctx.status(HttpStatus.NOT_FOUND);
                    ctx.json(new ErrorResponse("Book not found"));
                }
            );
        } catch (NumberFormatException e) {
            ctx.status(HttpStatus.BAD_REQUEST);
            ctx.json(new ErrorResponse("Invalid book ID format"));
        }
    }

    /**
     * POST /books - Create a new book.
     */
    public void create(Context ctx) {
        try {
            Book book = ctx.bodyAsClass(Book.class);
            
            if (book.getTitle() == null || book.getTitle().trim().isEmpty()) {
                ctx.status(HttpStatus.BAD_REQUEST);
                ctx.json(new ErrorResponse("Title is required"));
                return;
            }
            
            if (book.getAuthor() == null || book.getAuthor().trim().isEmpty()) {
                ctx.status(HttpStatus.BAD_REQUEST);
                ctx.json(new ErrorResponse("Author is required"));
                return;
            }
            
            Book created = repository.create(book);
            ctx.status(HttpStatus.CREATED);
            ctx.json(created);
        } catch (RuntimeException e) {
            if (e.getMessage().contains("ISBN already exists")) {
                ctx.status(HttpStatus.CONFLICT);
                ctx.json(new ErrorResponse("ISBN already exists: " + extractIsbn(e.getMessage())));
            } else if (e.getMessage().contains("UNIQUE constraint failed")) {
                ctx.status(HttpStatus.CONFLICT);
                ctx.json(new ErrorResponse("ISBN already exists (duplicate)"));
            } else {
                ctx.status(HttpStatus.INTERNAL_SERVER_ERROR);
                ctx.json(new ErrorResponse("Failed to create book: " + e.getMessage()));
            }
        }
    }

    /**
     * PUT /books/{id} - Update a book.
     */
    public void update(Context ctx) {
        String idParam = ctx.pathParam("id");
        
        try {
            Long id = Long.parseLong(idParam);
            Book book = ctx.bodyAsClass(Book.class);
            
            if (book.getTitle() == null || book.getTitle().trim().isEmpty()) {
                ctx.status(HttpStatus.BAD_REQUEST);
                ctx.json(new ErrorResponse("Title is required"));
                return;
            }
            
            Book updated = repository.update(id, book);
            if (updated != null) {
                ctx.status(HttpStatus.OK);
                ctx.json(updated);
            } else {
                ctx.status(HttpStatus.NOT_FOUND);
                ctx.json(new ErrorResponse("Book not found"));
            }
        } catch (NumberFormatException e) {
            ctx.status(HttpStatus.BAD_REQUEST);
            ctx.json(new ErrorResponse("Invalid book ID format"));
        }
    }

    /**
     * DELETE /books/{id} - Delete a book.
     */
    public void delete(Context ctx) {
        String idParam = ctx.pathParam("id");
        
        try {
            Long id = Long.parseLong(idParam);
            boolean deleted = repository.delete(id);
            
            if (deleted) {
                ctx.status(HttpStatus.NO_CONTENT);
            } else {
                ctx.status(HttpStatus.NOT_FOUND);
                ctx.json(new ErrorResponse("Book not found"));
            }
        } catch (NumberFormatException e) {
            ctx.status(HttpStatus.BAD_REQUEST);
            ctx.json(new ErrorResponse("Invalid book ID format"));
        }
    }

    /**
     * Extract ISBN from error message.
     */
    private String extractIsbn(String message) {
        if (message.contains("ISBN already exists: ")) {
            return message.substring(message.indexOf("ISBN already exists: ") + 21);
        }
        return "unknown";
    }

    /**
     * Error response model.
     */
    public static class ErrorResponse {
        private String error;

        public ErrorResponse(String error) {
            this.error = error;
        }

        public String getError() {
            return error;
        }

        public void setError(String error) {
            this.error = error;
        }
    }
}