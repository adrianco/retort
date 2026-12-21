package com.bookapi;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;

import static org.junit.jupiter.api.Assertions.*;

class BookApiIntegrationTest {

    private static final ObjectMapper MAPPER = new ObjectMapper();
    private BookStore store;
    private BookApiServer server;
    private HttpClient client;
    private String base;

    @BeforeEach
    void setUp() throws Exception {
        Path db = Files.createTempFile("books-test-", ".db");
        Files.delete(db); // let SQLite create a fresh file
        store = new BookStore(db);
        server = new BookApiServer(store, 0); // ephemeral port
        server.start();
        base = "http://127.0.0.1:" + server.port();
        client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
    }

    @AfterEach
    void tearDown() {
        server.close();
        store.close();
    }

    private HttpResponse<String> request(String method, String path, String body) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(base + path))
                .timeout(Duration.ofSeconds(10))
                .header("Content-Type", "application/json");
        b.method(method, body == null ? HttpRequest.BodyPublishers.noBody()
                : HttpRequest.BodyPublishers.ofString(body));
        return client.send(b.build(), HttpResponse.BodyHandlers.ofString());
    }

    private JsonNode json(HttpResponse<String> response) throws Exception {
        return MAPPER.readTree(response.body());
    }

    @Test
    void healthReturnsOk() throws Exception {
        HttpResponse<String> resp = request("GET", "/health", null);
        assertEquals(200, resp.statusCode());
        assertEquals("ok", json(resp).get("status").asText());
    }

    @Test
    void createThenGetById() throws Exception {
        HttpResponse<String> created = request("POST", "/books",
                "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"9780441172719\"}");
        assertEquals(201, created.statusCode());
        JsonNode body = json(created);
        assertEquals("Dune", body.get("title").asText());
        assertEquals("Frank Herbert", body.get("author").asText());
        assertEquals(1965, body.get("year").asInt());
        assertEquals("9780441172719", body.get("isbn").asText());
        long id = body.get("id").asLong();
        assertTrue(id > 0);

        HttpResponse<String> fetched = request("GET", "/books/" + id, null);
        assertEquals(200, fetched.statusCode());
        assertEquals("Dune", json(fetched).get("title").asText());
    }

    @Test
    void createWithOnlyRequiredFields() throws Exception {
        HttpResponse<String> resp = request("POST", "/books",
                "{\"title\":\"Minimal\",\"author\":\"Someone\"}");
        assertEquals(201, resp.statusCode());
        JsonNode body = json(resp);
        assertTrue(body.get("year").isNull());
        assertTrue(body.get("isbn").isNull());
    }

    @Test
    void createWithoutTitleOrAuthorIsRejected() throws Exception {
        assertEquals(400, request("POST", "/books", "{\"author\":\"No Title\"}").statusCode());
        assertEquals(400, request("POST", "/books", "{\"title\":\"No Author\"}").statusCode());
        assertEquals(400, request("POST", "/books", "{\"title\":\"  \",\"author\":\"Blank\"}").statusCode());
        assertEquals(400, request("POST", "/books", "not json").statusCode());
        assertEquals(400, request("POST", "/books",
                "{\"title\":\"T\",\"author\":\"A\",\"year\":\"nineteen\"}").statusCode());
        // Nothing was persisted by the rejected requests.
        assertEquals(0, json(request("GET", "/books", null)).size());
    }

    @Test
    void listAllAndFilterByAuthor() throws Exception {
        request("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");
        request("POST", "/books", "{\"title\":\"Dune Messiah\",\"author\":\"Frank Herbert\",\"year\":1969}");
        request("POST", "/books", "{\"title\":\"The Hobbit\",\"author\":\"J.R.R. Tolkien\",\"year\":1937}");

        JsonNode all = json(request("GET", "/books", null));
        assertEquals(3, all.size());

        JsonNode herbert = json(request("GET", "/books?author=Frank%20Herbert", null));
        assertEquals(2, herbert.size());
        assertTrue(herbert.toString().contains("Dune Messiah"));

        // Case-insensitive substring match.
        JsonNode tolkien = json(request("GET", "/books?author=tolkien", null));
        assertEquals(1, tolkien.size());
        assertEquals("The Hobbit", tolkien.get(0).get("title").asText());

        assertEquals(0, json(request("GET", "/books?author=Nobody", null)).size());
    }

    @Test
    void getMissingBookReturns404() throws Exception {
        assertEquals(404, request("GET", "/books/9999", null).statusCode());
        assertEquals(404, request("GET", "/books/not-a-number", null).statusCode());
    }

    @Test
    void updateBook() throws Exception {
        long id = json(request("POST", "/books",
                "{\"title\":\"Old\",\"author\":\"Author\",\"year\":2000}")).get("id").asLong();

        HttpResponse<String> updated = request("PUT", "/books/" + id,
                "{\"title\":\"New\",\"author\":\"Other Author\",\"year\":2024,\"isbn\":\"123\"}");
        assertEquals(200, updated.statusCode());
        JsonNode body = json(updated);
        assertEquals(id, body.get("id").asLong());
        assertEquals("New", body.get("title").asText());
        assertEquals("Other Author", body.get("author").asText());
        assertEquals(2024, body.get("year").asInt());

        assertEquals("New", json(request("GET", "/books/" + id, null)).get("title").asText());
    }

    @Test
    void updateMissingBookReturns404AndInvalidUpdateReturns400() throws Exception {
        assertEquals(404, request("PUT", "/books/9999",
                "{\"title\":\"T\",\"author\":\"A\"}").statusCode());
        long id = json(request("POST", "/books", "{\"title\":\"T\",\"author\":\"A\"}")).get("id").asLong();
        assertEquals(400, request("PUT", "/books/" + id, "{\"author\":\"Only Author\"}").statusCode());
        // Original row untouched by the rejected update.
        assertEquals("T", json(request("GET", "/books/" + id, null)).get("title").asText());
    }

    @Test
    void deleteBook() throws Exception {
        long id = json(request("POST", "/books", "{\"title\":\"Gone\",\"author\":\"A\"}")).get("id").asLong();
        assertEquals(204, request("DELETE", "/books/" + id, null).statusCode());
        assertEquals(404, request("GET", "/books/" + id, null).statusCode());
        assertEquals(404, request("DELETE", "/books/" + id, null).statusCode());
    }

    @Test
    void unknownRouteAndWrongMethod() throws Exception {
        assertEquals(404, request("GET", "/nope", null).statusCode());
        assertEquals(405, request("PATCH", "/books", null).statusCode());
        assertEquals(405, request("POST", "/health", null).statusCode());
    }
}
