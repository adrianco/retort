package com.example.books;

import com.sun.net.httpserver.HttpServer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

/** End-to-end tests over real HTTP against an in-memory database. */
class BookApiTest {

    private BookRepository repo;
    private HttpServer server;
    private HttpClient client;
    private String base;

    @BeforeEach
    void start() throws Exception {
        repo = new BookRepository("jdbc:sqlite::memory:");
        server = BookServer.create(repo, 0);
        server.start();
        base = "http://127.0.0.1:" + server.getAddress().getPort();
        client = HttpClient.newHttpClient();
    }

    @AfterEach
    void stop() throws Exception {
        server.stop(0);
        repo.close();
    }

    private HttpResponse<String> send(String method, String path, String body) throws Exception {
        HttpRequest.BodyPublisher pub = body == null
                ? HttpRequest.BodyPublishers.noBody()
                : HttpRequest.BodyPublishers.ofString(body, StandardCharsets.UTF_8);
        HttpRequest req = HttpRequest.newBuilder(URI.create(base + path))
                .method(method, pub)
                .header("Content-Type", "application/json")
                .build();
        return client.send(req, HttpResponse.BodyHandlers.ofString());
    }

    private static final String DUNE =
            "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"9780441013593\"}";

    @Test
    void healthCheck() throws Exception {
        HttpResponse<String> r = send("GET", "/health", null);
        assertEquals(200, r.statusCode());
        assertEquals("{\"status\":\"ok\"}", r.body());
    }

    @Test
    void fullCrudLifecycle() throws Exception {
        HttpResponse<String> created = send("POST", "/books", DUNE);
        assertEquals(201, created.statusCode());
        assertTrue(created.body().contains("\"id\":1"));
        assertTrue(created.body().contains("\"title\":\"Dune\""));

        HttpResponse<String> got = send("GET", "/books/1", null);
        assertEquals(200, got.statusCode());
        assertEquals(created.body(), got.body());

        HttpResponse<String> updated = send("PUT", "/books/1",
                "{\"title\":\"Dune Messiah\",\"author\":\"Frank Herbert\",\"year\":1969}");
        assertEquals(200, updated.statusCode());
        assertTrue(updated.body().contains("\"title\":\"Dune Messiah\""));
        assertTrue(updated.body().contains("\"isbn\":null"));

        assertEquals(204, send("DELETE", "/books/1", null).statusCode());
        assertEquals(404, send("GET", "/books/1", null).statusCode());
    }

    @Test
    void listAndAuthorFilter() throws Exception {
        send("POST", "/books", DUNE);
        send("POST", "/books", "{\"title\":\"Emma\",\"author\":\"Jane Austen\"}");

        HttpResponse<String> all = send("GET", "/books", null);
        assertEquals(200, all.statusCode());
        assertTrue(all.body().startsWith("[{") && all.body().endsWith("}]"));
        assertEquals(2, count(all.body(), "\"title\""));

        HttpResponse<String> filtered = send("GET", "/books?author=Jane%20Austen", null);
        assertEquals(200, filtered.statusCode());
        assertEquals(1, count(filtered.body(), "\"title\""));
        assertTrue(filtered.body().contains("Emma"));
    }

    @Test
    void validationRejectsMissingRequiredFields() throws Exception {
        HttpResponse<String> r = send("POST", "/books", "{\"year\":1900}");
        assertEquals(400, r.statusCode());
        assertTrue(r.body().contains("title is required"));
        assertTrue(r.body().contains("author is required"));

        assertEquals(400, send("POST", "/books", "{\"title\":\"  \",\"author\":\"A\"}").statusCode());
        assertEquals(400, send("POST", "/books", "{\"title\":\"T\",\"author\":\"A\",\"year\":\"1900\"}").statusCode());
        assertEquals(400, send("POST", "/books", "{not json").statusCode());
        assertEquals(400, send("POST", "/books", null).statusCode());
        assertEquals(400, send("PUT", "/books/1", "{\"author\":\"A\"}").statusCode());
    }

    @Test
    void unknownBookAndBadIdsReturn404() throws Exception {
        assertEquals(404, send("GET", "/books/999", null).statusCode());
        assertEquals(404, send("GET", "/books/abc", null).statusCode());
        assertEquals(404, send("PUT", "/books/999", DUNE).statusCode());
        assertEquals(404, send("DELETE", "/books/999", null).statusCode());
        assertEquals(404, send("GET", "/nope", null).statusCode());
    }

    @Test
    void wrongMethodReturns405() throws Exception {
        assertEquals(405, send("DELETE", "/books", null).statusCode());
        assertEquals(405, send("POST", "/health", null).statusCode());
    }

    private static int count(String haystack, String needle) {
        int n = 0;
        for (int i = haystack.indexOf(needle); i >= 0; i = haystack.indexOf(needle, i + 1)) {
            n++;
        }
        return n;
    }
}
