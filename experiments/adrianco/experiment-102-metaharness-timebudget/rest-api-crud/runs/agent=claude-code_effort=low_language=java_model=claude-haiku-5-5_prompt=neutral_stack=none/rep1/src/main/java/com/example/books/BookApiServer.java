package com.example.books;

import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Optional;

/**
 * HTTP layer for the book collection, built on the JDK's built-in {@link HttpServer}.
 *
 * <pre>
 * POST   /books            create (201 + Location)
 * GET    /books[?author=]  list
 * GET    /books/{id}       fetch
 * PUT    /books/{id}       replace (title and author required)
 * DELETE /books/{id}       delete (204)
 * GET    /health           liveness + database connectivity
 * </pre>
 */
public class BookApiServer {

    private static final ObjectMapper MAPPER = new ObjectMapper();
    private static final String JSON = "application/json; charset=utf-8";

    private final BookRepository repository;
    private final HttpServer server;

    /**
     * @param port TCP port to bind; use {@code 0} for an ephemeral port
     */
    public BookApiServer(BookRepository repository, int port) throws IOException {
        this.repository = repository;
        this.server = HttpServer.create(new InetSocketAddress("0.0.0.0", port), 0);
        this.server.createContext("/", this::dispatch);
    }

    public void start() {
        server.start();
    }

    public void stop() {
        server.stop(0);
    }

    /** The port actually bound (useful when constructed with port 0). */
    public int getPort() {
        return server.getAddress().getPort();
    }

    private void dispatch(HttpExchange exchange) throws IOException {
        try {
            String path = normalise(exchange.getRequestURI().getPath());
            if (path.equals("/health")) {
                if ("GET".equals(exchange.getRequestMethod())) {
                    health(exchange);
                } else {
                    methodNotAllowed(exchange, "GET");
                }
            } else if (path.equals("/books")) {
                switch (exchange.getRequestMethod()) {
                    case "GET" -> listBooks(exchange);
                    case "POST" -> createBook(exchange);
                    default -> methodNotAllowed(exchange, "GET, POST");
                }
            } else if (path.startsWith("/books/")) {
                String idPart = path.substring("/books/".length());
                if (idPart.contains("/")) {
                    notFound(exchange);
                    return;
                }
                long id = parseId(idPart);
                switch (exchange.getRequestMethod()) {
                    case "GET" -> getBook(exchange, id);
                    case "PUT" -> updateBook(exchange, id);
                    case "DELETE" -> deleteBook(exchange, id);
                    default -> methodNotAllowed(exchange, "GET, PUT, DELETE");
                }
            } else {
                notFound(exchange);
            }
        } catch (BadRequestException e) {
            sendError(exchange, 400, e.getMessage(), List.of());
        } catch (ValidationException e) {
            sendError(exchange, 400, "validation failed", e.getErrors());
        } catch (RuntimeException e) {
            sendError(exchange, 500, "internal server error", List.of());
        } finally {
            exchange.close();
        }
    }

    private void health(HttpExchange exchange) throws IOException {
        boolean dbUp = repository.ping();
        ObjectNode body = MAPPER.createObjectNode();
        body.put("status", dbUp ? "UP" : "DOWN");
        ObjectNode checks = body.putObject("checks");
        checks.put("database", dbUp ? "UP" : "DOWN");
        send(exchange, dbUp ? 200 : 503, body);
    }

    private void listBooks(HttpExchange exchange) throws IOException {
        String author = queryParam(exchange, "author");
        if (author != null && author.isBlank()) {
            throw new BadRequestException("author filter must not be blank");
        }
        ArrayNode array = MAPPER.createArrayNode();
        for (Book book : repository.findAll(author)) {
            array.add(toJson(book));
        }
        send(exchange, 200, array);
    }

    private void createBook(HttpExchange exchange) throws IOException {
        Book book = BookValidator.fromJson(readBody(exchange));
        Book created = repository.create(book);
        exchange.getResponseHeaders().set("Location", "/books/" + created.id());
        send(exchange, 201, toJson(created));
    }

    private void getBook(HttpExchange exchange, long id) throws IOException {
        Optional<Book> book = repository.findById(id);
        if (book.isEmpty()) {
            notFound(exchange);
            return;
        }
        send(exchange, 200, toJson(book.get()));
    }

    private void updateBook(HttpExchange exchange, long id) throws IOException {
        Book book = BookValidator.fromJson(readBody(exchange));
        Optional<Book> updated = repository.update(id, book);
        if (updated.isEmpty()) {
            notFound(exchange);
            return;
        }
        send(exchange, 200, toJson(updated.get()));
    }

    private void deleteBook(HttpExchange exchange, long id) throws IOException {
        if (!repository.delete(id)) {
            notFound(exchange);
            return;
        }
        exchange.sendResponseHeaders(204, -1);
    }

    // ---- helpers ----

    private static String normalise(String path) {
        if (path.length() > 1 && path.endsWith("/")) {
            return path.substring(0, path.length() - 1);
        }
        return path;
    }

    private static long parseId(String raw) {
        try {
            long id = Long.parseLong(raw);
            if (id < 1) {
                throw new BadRequestException("id must be a positive integer");
            }
            return id;
        } catch (NumberFormatException e) {
            throw new BadRequestException("id must be a positive integer");
        }
    }

    private static JsonNode readBody(HttpExchange exchange) throws IOException {
        byte[] bytes;
        try (InputStream in = exchange.getRequestBody()) {
            bytes = in.readAllBytes();
        }
        if (bytes.length == 0) {
            throw new BadRequestException("request body is required");
        }
        try {
            return MAPPER.readTree(bytes);
        } catch (JsonProcessingException e) {
            throw new BadRequestException("malformed JSON: " + e.getOriginalMessage());
        }
    }

    private static String queryParam(HttpExchange exchange, String name) {
        String query = exchange.getRequestURI().getRawQuery();
        if (query == null) {
            return null;
        }
        for (String pair : query.split("&")) {
            int eq = pair.indexOf('=');
            String key = eq < 0 ? pair : pair.substring(0, eq);
            if (URLDecoder.decode(key, StandardCharsets.UTF_8).equals(name)) {
                String value = eq < 0 ? "" : pair.substring(eq + 1);
                return URLDecoder.decode(value, StandardCharsets.UTF_8);
            }
        }
        return null;
    }

    private static ObjectNode toJson(Book book) {
        ObjectNode node = MAPPER.createObjectNode();
        node.put("id", book.id());
        node.put("title", book.title());
        node.put("author", book.author());
        if (book.year() == null) {
            node.putNull("year");
        } else {
            node.put("year", book.year());
        }
        if (book.isbn() == null) {
            node.putNull("isbn");
        } else {
            node.put("isbn", book.isbn());
        }
        return node;
    }

    private static void methodNotAllowed(HttpExchange exchange, String allow) throws IOException {
        exchange.getResponseHeaders().set("Allow", allow);
        sendError(exchange, 405, "method not allowed", List.of());
    }

    private static void notFound(HttpExchange exchange) throws IOException {
        sendError(exchange, 404, "not found", List.of());
    }

    private static void sendError(HttpExchange exchange, int status, String message, List<String> details)
            throws IOException {
        if (exchange.getResponseCode() != -1) {
            return; // response already committed
        }
        ObjectNode body = MAPPER.createObjectNode();
        body.put("error", message);
        if (!details.isEmpty()) {
            ArrayNode arr = body.putArray("details");
            details.forEach(arr::add);
        }
        send(exchange, status, body);
    }

    private static void send(HttpExchange exchange, int status, JsonNode body) throws IOException {
        byte[] bytes = MAPPER.writeValueAsBytes(body);
        exchange.getResponseHeaders().set("Content-Type", JSON);
        exchange.sendResponseHeaders(status, bytes.length);
        try (OutputStream out = exchange.getResponseBody()) {
            out.write(bytes);
        }
    }

    /** Signals a 4xx client error with a message for the response body. */
    private static class BadRequestException extends RuntimeException {
        BadRequestException(String message) {
            super(message);
        }
    }

}
