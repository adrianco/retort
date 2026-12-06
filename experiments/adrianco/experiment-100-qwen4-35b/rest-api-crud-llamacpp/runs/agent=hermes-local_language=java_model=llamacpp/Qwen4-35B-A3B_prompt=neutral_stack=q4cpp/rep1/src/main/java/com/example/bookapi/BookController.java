package com.example.bookapi;

import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.ObjectMapper;
import io.javalin.Javalin;
import io.javalin.http.Context;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * HTTP routes for the book collection API.
 *
 * <ul>
 *   <li>GET    /health      — health check</li>
 *   <li>GET    /books       — list all books, optional ?author= filter (case-insensitive exact match)</li>
 *   <li>POST   /books       — create a book (title and author required)</li>
 *   <li>GET    /books/{id}  — fetch one book</li>
 *   <li>PUT    /books/{id}  — replace a book (title and author required)</li>
 *   <li>DELETE /books/{id}  — delete a book</li>
 * </ul>
 */
public class BookController {

    private final BookRepository repository;
    private final ObjectMapper objectMapper = new ObjectMapper();

    public BookController(BookRepository repository) {
        this.repository = repository;
    }

    public void register(Javalin app) {
        app.get("/health", this::health);
        app.get("/books", this::listBooks);
        app.post("/books", this::createBook);
        app.get("/books/{id}", this::getBook);
        app.put("/books/{id}", this::updateBook);
        app.delete("/books/{id}", this::deleteBook);
    }

    private void health(Context ctx) {
        ctx.json(Map.of("status", "ok"));
    }

    private void listBooks(Context ctx) {
        String author = ctx.queryParam("author");
        List<Book> books = (author == null || author.isBlank())
                ? repository.findAll()
                : repository.findByAuthor(author.trim());
        ctx.json(books);
    }

    private void createBook(Context ctx) {
        BookRequest request;
        try {
            request = parseBookRequest(ctx);
        } catch (MalformedBodyException e) {
            badRequest(ctx, e.getMessage());
            return;
        }
        List<String> errors = validate(request);
        if (!errors.isEmpty()) {
            badRequest(ctx, String.join("; ", errors));
            return;
        }
        Book created = repository.create(toBook(request));
        ctx.status(201);
        ctx.header("Location", "/books/" + created.id());
        ctx.json(created);
    }

    private void getBook(Context ctx) {
        Optional<Long> id = parseId(ctx);
        if (id.isEmpty()) {
            badRequest(ctx, "book id must be an integer");
            return;
        }
        Optional<Book> book = repository.findById(id.get());
        if (book.isEmpty()) {
            notFound(ctx);
            return;
        }
        ctx.json(book.get());
    }

    private void updateBook(Context ctx) {
        Optional<Long> id = parseId(ctx);
        if (id.isEmpty()) {
            badRequest(ctx, "book id must be an integer");
            return;
        }
        BookRequest request;
        try {
            request = parseBookRequest(ctx);
        } catch (MalformedBodyException e) {
            badRequest(ctx, e.getMessage());
            return;
        }
        List<String> errors = validate(request);
        if (!errors.isEmpty()) {
            badRequest(ctx, String.join("; ", errors));
            return;
        }
        if (!repository.update(id.get(), toBook(request))) {
            notFound(ctx);
            return;
        }
        ctx.json(repository.findById(id.get()).orElseThrow());
    }

    private void deleteBook(Context ctx) {
        Optional<Long> id = parseId(ctx);
        if (id.isEmpty()) {
            badRequest(ctx, "book id must be an integer");
            return;
        }
        if (!repository.delete(id.get())) {
            notFound(ctx);
            return;
        }
        ctx.status(204);
    }

    private BookRequest parseBookRequest(Context ctx) throws MalformedBodyException {
        String body = ctx.body();
        if (body == null || body.isBlank()) {
            throw new MalformedBodyException("request body is required");
        }
        try {
            return objectMapper.readValue(body, BookRequest.class);
        } catch (JsonProcessingException e) {
            throw new MalformedBodyException("request body is not valid JSON");
        }
    }

    private static List<String> validate(BookRequest request) {
        List<String> errors = new ArrayList<>();
        if (request.title() == null || request.title().isBlank()) {
            errors.add("title is required");
        }
        if (request.author() == null || request.author().isBlank()) {
            errors.add("author is required");
        }
        return errors;
    }

    private static Book toBook(BookRequest request) {
        String isbn = (request.isbn() == null || request.isbn().isBlank()) ? null : request.isbn().trim();
        return new Book(null, request.title().trim(), request.author().trim(), request.year(), isbn);
    }

    private static Optional<Long> parseId(Context ctx) {
        try {
            return Optional.of(Long.parseLong(ctx.pathParam("id")));
        } catch (NumberFormatException e) {
            return Optional.empty();
        }
    }

    private static void badRequest(Context ctx, String message) {
        ctx.status(400);
        ctx.json(Map.of("error", message));
    }

    private static void notFound(Context ctx) {
        ctx.status(404);
        ctx.json(Map.of("error", "book not found"));
    }

    private static class MalformedBodyException extends Exception {
        MalformedBodyException(String message) {
            super(message);
        }
    }
}