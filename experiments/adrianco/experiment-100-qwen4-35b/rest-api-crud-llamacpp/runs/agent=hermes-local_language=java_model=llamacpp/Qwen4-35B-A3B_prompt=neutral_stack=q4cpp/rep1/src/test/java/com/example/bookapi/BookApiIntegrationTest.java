package com.example.bookapi;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import io.javalin.Javalin;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.sql.SQLException;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * End-to-end integration tests: each test boots the real HTTP server on a
 * random port against a fresh in-memory SQLite database and exercises the
 * endpoints with java.net.http.HttpClient.
 */
class BookApiIntegrationTest {

    private static final HttpClient CLIENT = HttpClient.newHttpClient();
    private static final ObjectMapper MAPPER = new ObjectMapper();

    private Javalin app;
    private BookRepository repository;
    private String baseUrl;

    @BeforeEach
    void startServerWithFreshDatabase() throws SQLException {
        repository = new BookRepository("jdbc:sqlite::memory:");
        app = Javalin.create();
        new BookController(repository).register(app);
        app.start(0);
        assertTrue(app.port() > 0, "server should bind to a real port");
        baseUrl = "http://localhost:" + app.port();
    }

    @AfterEach
    void stopServer() throws SQLException {
        app.stop();
        repository.close();
    }

    private HttpResponse<String> exchange(String method, String path, String jsonBody) throws Exception {
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create(baseUrl + path));
        if (jsonBody != null) {
            builder.header("Content-Type", "application/json");
            builder.method(method, HttpRequest.BodyPublishers.ofString(jsonBody));
        } else {
            builder.method(method, HttpRequest.BodyPublishers.noBody());
        }
        return CLIENT.send(builder.build(), HttpResponse.BodyHandlers.ofString());
    }

    private JsonNode json(String body) throws Exception {
        return MAPPER.readTree(body);
    }

    @Test
    void healthCheckReturnsOk() throws Exception {
        HttpResponse<String> response = exchange("GET", "/health", null);

        assertEquals(200, response.statusCode());
        assertEquals("ok", json(response.body()).get("status").asText());
    }

    @Test
    void createBookReturns201WithLocationHeaderAndJsonBody() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books",
                "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"978-0441013593\"}");

        assertEquals(201, response.statusCode());
        assertEquals("/books/1", response.headers().firstValue("Location").orElseThrow());
        JsonNode book = json(response.body());
        assertEquals(1, book.get("id").asInt());
        assertEquals("Dune", book.get("title").asText());
        assertEquals("Frank Herbert", book.get("author").asText());
        assertEquals(1965, book.get("year").asInt());
        assertEquals("978-0441013593", book.get("isbn").asText());
    }

    @Test
    void createBookAcceptsOnlyRequiredFields() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books",
                "{\"title\":\"Solaris\",\"author\":\"Stanislaw Lem\"}");

        assertEquals(201, response.statusCode());
        JsonNode book = json(response.body());
        assertEquals("Solaris", book.get("title").asText());
        JsonNode year = book.get("year");
        assertTrue(year == null || year.isNull(), "year should be absent or null when not provided");
    }

    @Test
    void createBookWithoutTitleReturns400() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books", "{\"author\":\"Frank Herbert\"}");

        assertEquals(400, response.statusCode());
        assertTrue(json(response.body()).get("error").asText().contains("title is required"));
    }

    @Test
    void createBookWithoutAuthorReturns400() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books", "{\"title\":\"Dune\"}");

        assertEquals(400, response.statusCode());
        assertTrue(json(response.body()).get("error").asText().contains("author is required"));
    }

    @Test
    void createBookWithBlankTitleReturns400() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books",
                "{\"title\":\"   \",\"author\":\"Frank Herbert\"}");

        assertEquals(400, response.statusCode());
    }

    @Test
    void createBookWithMalformedJsonReturns400() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books", "this is not json {");

        assertEquals(400, response.statusCode());
        assertTrue(json(response.body()).get("error").asText().contains("not valid JSON"));
    }

    @Test
    void createBookWithEmptyBodyReturns400() throws Exception {
        HttpResponse<String> response = exchange("POST", "/books", "");

        assertEquals(400, response.statusCode());
        assertTrue(json(response.body()).get("error").asText().contains("body is required"));
    }

    @Test
    void listBooksReturnsAllBooksInInsertionOrder() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");
        exchange("POST", "/books", "{\"title\":\"Neuromancer\",\"author\":\"William Gibson\",\"year\":1988}");

        HttpResponse<String> response = exchange("GET", "/books", null);

        assertEquals(200, response.statusCode());
        JsonNode books = json(response.body());
        assertTrue(books.isArray());
        assertEquals(2, books.size());
        assertEquals("Dune", books.get(0).get("title").asText());
        assertEquals("Neuromancer", books.get(1).get("title").asText());
    }

    @Test
    void listBooksFiltersByAuthorCaseInsensitively() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");
        exchange("POST", "/books", "{\"title\":\"Neuromancer\",\"author\":\"William Gibson\"}");

        HttpResponse<String> response = exchange("GET",
                "/books?author=" + URLEncoder.encode("frank HERBERT", StandardCharsets.UTF_8)
                        .replace("+", "%20"),
                null);

        assertEquals(200, response.statusCode());
        JsonNode books = json(response.body());
        assertEquals(1, books.size());
        assertEquals("Dune", books.get(0).get("title").asText());
    }

    @Test
    void listBooksWithUnknownAuthorReturnsEmptyArray() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");

        HttpResponse<String> response = exchange("GET", "/books?author=nobody", null);

        assertEquals(200, response.statusCode());
        JsonNode books = json(response.body());
        assertTrue(books.isArray());
        assertEquals(0, books.size());
    }

    @Test
    void getBookByIdReturnsTheBook() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");

        HttpResponse<String> response = exchange("GET", "/books/1", null);

        assertEquals(200, response.statusCode());
        JsonNode book = json(response.body());
        assertEquals(1, book.get("id").asInt());
        assertEquals("Dune", book.get("title").asText());
        assertEquals("Frank Herbert", book.get("author").asText());
    }

    @Test
    void getBookByIdReturns404ForUnknownBook() throws Exception {
        HttpResponse<String> response = exchange("GET", "/books/999", null);

        assertEquals(404, response.statusCode());
        assertEquals("book not found", json(response.body()).get("error").asText());
    }

    @Test
    void getBookWithNonNumericIdReturns400() throws Exception {
        HttpResponse<String> response = exchange("GET", "/books/abc", null);

        assertEquals(400, response.statusCode());
    }

    @Test
    void updateBookReplacesBookAndReturns200() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");

        HttpResponse<String> response = exchange("PUT", "/books/1",
                "{\"title\":\"Dune Messiah\",\"author\":\"Frank Herbert\",\"year\":1969,\"isbn\":\"978-0441172719\"}");

        assertEquals(200, response.statusCode());
        JsonNode updated = json(response.body());
        assertEquals(1, updated.get("id").asInt());
        assertEquals("Dune Messiah", updated.get("title").asText());
        assertEquals(1969, updated.get("year").asInt());

        // and the change is persisted
        HttpResponse<String> fetched = exchange("GET", "/books/1", null);
        assertEquals("Dune Messiah", json(fetched.body()).get("title").asText());
    }

    @Test
    void updateBookReturns404ForUnknownBook() throws Exception {
        HttpResponse<String> response = exchange("PUT", "/books/999",
                "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");

        assertEquals(404, response.statusCode());
    }

    @Test
    void updateBookWithMissingAuthorReturns400() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");

        HttpResponse<String> response = exchange("PUT", "/books/1", "{\"title\":\"Dune Messiah\"}");

        assertEquals(400, response.statusCode());
        assertTrue(json(response.body()).get("error").asText().contains("author is required"));
    }

    @Test
    void deleteBookReturns204AndSubsequentGetReturns404() throws Exception {
        exchange("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");

        HttpResponse<String> delete = exchange("DELETE", "/books/1", null);
        assertEquals(204, delete.statusCode());
        assertTrue(delete.body().isEmpty());

        HttpResponse<String> get = exchange("GET", "/books/1", null);
        assertEquals(404, get.statusCode());
    }

    @Test
    void deleteBookReturns404ForUnknownBook() throws Exception {
        HttpResponse<String> response = exchange("DELETE", "/books/999", null);

        assertEquals(404, response.statusCode());
    }
}