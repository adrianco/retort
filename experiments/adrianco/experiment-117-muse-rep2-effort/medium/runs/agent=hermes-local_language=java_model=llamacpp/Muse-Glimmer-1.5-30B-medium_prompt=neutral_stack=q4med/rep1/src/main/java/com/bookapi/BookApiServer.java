package com.bookapi;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.Executors;

/**
 * HTTP layer: routing, JSON parsing/validation, status codes. Persistence
 * is delegated to {@link BookStore}; tests spin this up on an ephemeral port.
 */
public class BookApiServer implements AutoCloseable {

    private static final ObjectMapper MAPPER = new ObjectMapper();

    private final BookStore store;
    private final HttpServer server;

    public BookApiServer(BookStore store, int port) throws IOException {
        this.store = store;
        server = HttpServer.create(new InetSocketAddress("127.0.0.1", port), 0);
        server.createContext("/", this::handle);
        server.setExecutor(Executors.newCachedThreadPool());
    }

    public void start() {
        server.start();
    }

    public int port() {
        return server.getAddress().getPort();
    }

    @Override
    public void close() {
        server.stop(0);
    }

    private void handle(HttpExchange exchange) throws IOException {
        try {
            route(exchange);
        } catch (Exception e) {
            e.printStackTrace();
            try {
                sendJson(exchange, 500, Map.of("error", "Internal server error"));
            } catch (Exception ignored) {
                // Connection already closed / response already sent.
            }
        }
    }

    private void route(HttpExchange exchange) throws IOException {
        String method = exchange.getRequestMethod();
        String path = exchange.getRequestURI().getPath();
        // Normalize a single trailing slash (except root).
        if (path.length() > 1 && path.endsWith("/")) {
            path = path.substring(0, path.length() - 1);
        }

        if (path.equals("/health")) {
            if (!method.equals("GET")) {
                sendJson(exchange, 405, Map.of("error", "Method not allowed"));
                return;
            }
            sendJson(exchange, 200, Map.of("status", "ok"));
            return;
        }

        if (path.equals("/books")) {
            switch (method) {
                case "POST" -> createBook(exchange);
                case "GET" -> listBooks(exchange);
                default -> sendJson(exchange, 405, Map.of("error", "Method not allowed"));
            }
            return;
        }

        if (path.startsWith("/books/")) {
            String idPart = path.substring("/books/".length());
            if (idPart.isEmpty() || idPart.contains("/")) {
                sendJson(exchange, 404, Map.of("error", "Not found"));
                return;
            }
            long id;
            try {
                id = Long.parseLong(idPart);
            } catch (NumberFormatException e) {
                sendJson(exchange, 404, Map.of("error", "Book not found"));
                return;
            }
            switch (method) {
                case "GET" -> getBook(exchange, id);
                case "PUT" -> updateBook(exchange, id);
                case "DELETE" -> deleteBook(exchange, id);
                default -> sendJson(exchange, 405, Map.of("error", "Method not allowed"));
            }
            return;
        }

        sendJson(exchange, 404, Map.of("error", "Not found"));
    }

    private void createBook(HttpExchange exchange) throws IOException {
        BookInput input;
        try {
            input = parseBookInput(exchange);
        } catch (ValidationException e) {
            sendJson(exchange, 400, Map.of("error", e.getMessage()));
            return;
        }
        Book created = store.create(input.title(), input.author(), input.year(), input.isbn());
        exchange.getResponseHeaders().set("Location", "/books/" + created.id());
        sendJson(exchange, 201, created);
    }

    private void listBooks(HttpExchange exchange) throws IOException {
        String author = queryParams(exchange.getRequestURI()).get("author");
        sendJson(exchange, 200, store.list(author));
    }

    private void getBook(HttpExchange exchange, long id) throws IOException {
        Optional<Book> book = store.findById(id);
        if (book.isPresent()) {
            sendJson(exchange, 200, book.get());
        } else {
            sendJson(exchange, 404, Map.of("error", "Book not found"));
        }
    }

    private void updateBook(HttpExchange exchange, long id) throws IOException {
        BookInput input;
        try {
            input = parseBookInput(exchange);
        } catch (ValidationException e) {
            sendJson(exchange, 400, Map.of("error", e.getMessage()));
            return;
        }
        Optional<Book> updated = store.update(id, input.title(), input.author(), input.year(), input.isbn());
        if (updated.isPresent()) {
            sendJson(exchange, 200, updated.get());
        } else {
            sendJson(exchange, 404, Map.of("error", "Book not found"));
        }
    }

    private void deleteBook(HttpExchange exchange, long id) throws IOException {
        if (store.delete(id)) {
            exchange.sendResponseHeaders(204, -1);
        } else {
            sendJson(exchange, 404, Map.of("error", "Book not found"));
        }
    }

    private record BookInput(String title, String author, Integer year, String isbn) {}

    private BookInput parseBookInput(HttpExchange exchange) throws IOException, ValidationException {
        String body = new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8);
        if (body.isBlank()) {
            throw new ValidationException("Request body must be a JSON object");
        }
        JsonNode node;
        try {
            node = MAPPER.readTree(body);
        } catch (IOException e) {
            throw new ValidationException("Request body is not valid JSON");
        }
        if (!node.isObject()) {
            throw new ValidationException("Request body must be a JSON object");
        }

        String title = text(node, "title");
        String author = text(node, "author");
        if (title == null || title.isBlank()) {
            throw new ValidationException("title is required and must be a non-empty string");
        }
        if (author == null || author.isBlank()) {
            throw new ValidationException("author is required and must be a non-empty string");
        }

        Integer year = null;
        if (node.hasNonNull("year")) {
            JsonNode y = node.get("year");
            if (!y.isIntegralNumber()) {
                throw new ValidationException("year must be an integer");
            }
            year = y.intValue();
        }
        String isbn = text(node, "isbn");
        return new BookInput(title, author, year, isbn);
    }

    private static String text(JsonNode node, String field) throws ValidationException {
        if (!node.hasNonNull(field)) {
            return null;
        }
        JsonNode value = node.get(field);
        if (!value.isTextual()) {
            throw new ValidationException(field + " must be a string");
        }
        return value.asText();
    }

    private static Map<String, String> queryParams(URI uri) {
        Map<String, String> params = new LinkedHashMap<>();
        String raw = uri.getRawQuery();
        if (raw == null || raw.isEmpty()) {
            return params;
        }
        for (String pair : raw.split("&")) {
            int eq = pair.indexOf('=');
            if (eq < 0) {
                params.put(urlDecode(pair), "");
            } else {
                params.put(urlDecode(pair.substring(0, eq)), urlDecode(pair.substring(eq + 1)));
            }
        }
        return params;
    }

    private static String urlDecode(String value) {
        return URLDecoder.decode(value, StandardCharsets.UTF_8);
    }

    private static void sendJson(HttpExchange exchange, int status, Object body) throws IOException {
        byte[] bytes = MAPPER.writeValueAsBytes(body);
        exchange.getResponseHeaders().set("Content-Type", "application/json");
        exchange.sendResponseHeaders(status, bytes.length);
        try (OutputStream out = exchange.getResponseBody()) {
            out.write(bytes);
        }
    }

    private static final class ValidationException extends Exception {
        ValidationException(String message) {
            super(message);
        }
    }
}
