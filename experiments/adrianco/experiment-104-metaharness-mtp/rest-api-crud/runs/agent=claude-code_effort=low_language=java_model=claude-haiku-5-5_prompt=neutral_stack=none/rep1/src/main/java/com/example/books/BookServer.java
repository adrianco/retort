package com.example.books;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.sql.SQLException;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * HTTP layer for the book collection. Exposes:
 * <ul>
 *   <li>POST /books, GET /books[?author=], GET/PUT/DELETE /books/{id}</li>
 *   <li>GET /health</li>
 * </ul>
 */
public final class BookServer {

    private static final int MAX_BODY_BYTES = 64 * 1024;

    private BookServer() {
    }

    /** Creates (but does not start) a server bound to {@code port}; use 0 for an ephemeral port. */
    public static HttpServer create(BookRepository repository, int port) throws IOException {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", port), 0);
        server.createContext("/", exchange -> handle(repository, exchange));
        return server;
    }

    static void handle(BookRepository repo, HttpExchange ex) throws IOException {
        try {
            Response r = route(repo, ex);
            send(ex, r.status(), r.body());
        } catch (ApiException e) {
            send(ex, e.status, "{\"error\":" + Json.quote(e.getMessage()) + "}");
        } catch (SQLException | RuntimeException e) {
            send(ex, 500, "{\"error\":\"internal server error\"}");
        } finally {
            ex.close();
        }
    }

    private static Response route(BookRepository repo, HttpExchange ex) throws SQLException, IOException {
        String path = ex.getRequestURI().getPath();
        String method = ex.getRequestMethod();
        String[] parts = path.split("/");
        // "/books" -> ["", "books"]; "/books/3" -> ["", "books", "3"]

        if (parts.length == 2 && parts[1].equals("health")) {
            requireMethod(method, "GET");
            boolean ok = repo.ping();
            return new Response(ok ? 200 : 503, "{\"status\":\"" + (ok ? "ok" : "down") + "\"}");
        }

        if (parts.length == 2 && parts[1].equals("books")) {
            switch (method) {
                case "GET":
                    return listBooks(repo, ex);
                case "POST":
                    return createBook(repo, ex);
                default:
                    throw new ApiException(405, "method not allowed");
            }
        }

        if (parts.length == 3 && parts[1].equals("books")) {
            long id = parseId(parts[2]);
            switch (method) {
                case "GET":
                    return getBook(repo, id);
                case "PUT":
                    return updateBook(repo, id, ex);
                case "DELETE":
                    return deleteBook(repo, id);
                default:
                    throw new ApiException(405, "method not allowed");
            }
        }

        throw new ApiException(404, "not found");
    }

    private static Response listBooks(BookRepository repo, HttpExchange ex) throws SQLException {
        String author = queryParam(ex.getRequestURI().getRawQuery(), "author");
        if (author != null && author.isBlank()) {
            throw new ApiException(400, "author filter must not be blank");
        }
        List<Book> books = repo.findAll(author);
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < books.size(); i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(toJson(books.get(i)));
        }
        return new Response(200, sb.append(']').toString());
    }

    private static Response createBook(BookRepository repo, HttpExchange ex) throws SQLException, IOException {
        Book input = BookValidator.validate(readBody(ex), null);
        Book created = repo.create(input);
        return new Response(201, toJson(created));
    }

    private static Response getBook(BookRepository repo, long id) throws SQLException {
        Optional<Book> book = repo.findById(id);
        return book.map(b -> new Response(200, toJson(b)))
                .orElseThrow(() -> new ApiException(404, "book not found"));
    }

    private static Response updateBook(BookRepository repo, long id, HttpExchange ex)
            throws SQLException, IOException {
        Book input = BookValidator.validate(readBody(ex), id);
        if (!repo.update(id, input)) {
            throw new ApiException(404, "book not found");
        }
        return new Response(200, toJson(input.withId(id)));
    }

    private static Response deleteBook(BookRepository repo, long id) throws SQLException {
        if (!repo.delete(id)) {
            throw new ApiException(404, "book not found");
        }
        return new Response(204, "");
    }

    private static Map<String, Object> readBody(HttpExchange ex) throws IOException {
        byte[] bytes = ex.getRequestBody().readNBytes(MAX_BODY_BYTES + 1);
        if (bytes.length > MAX_BODY_BYTES) {
            throw new ApiException(413, "request body too large");
        }
        String text = new String(bytes, StandardCharsets.UTF_8);
        try {
            return Json.parseObject(text);
        } catch (IllegalArgumentException e) {
            throw new ApiException(400, e.getMessage());
        }
    }

    private static long parseId(String raw) {
        try {
            long id = Long.parseLong(raw);
            if (id > 0) {
                return id;
            }
        } catch (NumberFormatException ignored) {
            // fall through to 404: an unparseable id names no book
        }
        throw new ApiException(404, "book not found");
    }

    private static void requireMethod(String actual, String expected) {
        if (!expected.equals(actual)) {
            throw new ApiException(405, "method not allowed");
        }
    }

    /** Returns the decoded value of {@code name} in a raw query string, or null if absent. */
    static String queryParam(String rawQuery, String name) {
        if (rawQuery == null) {
            return null;
        }
        for (String pair : rawQuery.split("&")) {
            int eq = pair.indexOf('=');
            String key = URLDecoder.decode(eq < 0 ? pair : pair.substring(0, eq), StandardCharsets.UTF_8);
            if (key.equals(name)) {
                return eq < 0 ? "" : URLDecoder.decode(pair.substring(eq + 1), StandardCharsets.UTF_8);
            }
        }
        return null;
    }

    static String toJson(Book b) {
        return "{\"id\":" + b.id()
                + ",\"title\":" + Json.quote(b.title())
                + ",\"author\":" + Json.quote(b.author())
                + ",\"year\":" + (b.year() == null ? "null" : b.year())
                + ",\"isbn\":" + Json.quote(b.isbn())
                + "}";
    }

    private static void send(HttpExchange ex, int status, String body) throws IOException {
        byte[] bytes = body.getBytes(StandardCharsets.UTF_8);
        ex.getResponseHeaders().set("Content-Type", "application/json; charset=utf-8");
        if (status == 204) {
            ex.sendResponseHeaders(status, -1);
            return;
        }
        ex.sendResponseHeaders(status, bytes.length);
        try (OutputStream os = ex.getResponseBody()) {
            os.write(bytes);
        }
    }

    private record Response(int status, String body) {
    }

    static final class ApiException extends RuntimeException {
        final int status;

        ApiException(int status, String message) {
            super(message);
            this.status = status;
        }
    }
}
