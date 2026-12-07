package com.example.books;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

/** End-to-end tests exercising the HTTP API over a real socket with an in-memory database. */
class BookApiServerTest {

    private static final ObjectMapper MAPPER = new ObjectMapper();

    private BookRepository repository;
    private BookApiServer server;
    private HttpClient client;
    private String base;

    @BeforeEach
    void setUp() throws IOException {
        repository = new BookRepository("jdbc:sqlite::memory:");
        server = new BookApiServer(repository, 0);
        server.start();
        client = HttpClient.newHttpClient();
        base = "http://localhost:" + server.getPort();
    }

    @AfterEach
    void tearDown() {
        server.stop();
        repository.close();
    }

    @Test
    void createThenFetchBookRoundTrips() throws Exception {
        HttpResponse<String> created = send("POST", "/books",
                "{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"978-0-441-17271-9\"}");

        assertEquals(201, created.statusCode());
        JsonNode body = json(created);
        long id = body.get("id").asLong();
        assertEquals("Dune", body.get("title").asText());
        assertEquals("9780441172719", body.get("isbn").asText(), "ISBN should be normalised");
        assertEquals("/books/" + id, created.headers().firstValue("Location").orElseThrow());

        HttpResponse<String> fetched = send("GET", "/books/" + id, null);
        assertEquals(200, fetched.statusCode());
        assertEquals(body, json(fetched));
    }

    @Test
    void createRejectsMissingRequiredFieldsWithBadRequest() throws Exception {
        HttpResponse<String> response = send("POST", "/books", "{\"year\":2000}");

        assertEquals(400, response.statusCode());
        JsonNode body = json(response);
        assertEquals("validation failed", body.get("error").asText());
        assertTrue(body.get("details").toString().contains("title is required"));
        assertTrue(body.get("details").toString().contains("author is required"));
    }

    @Test
    void createRejectsMalformedJson() throws Exception {
        assertEquals(400, send("POST", "/books", "{not json").statusCode());
        assertEquals(400, send("POST", "/books", "").statusCode());
    }

    @Test
    void listFiltersByAuthorCaseInsensitively() throws Exception {
        send("POST", "/books", "{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}");
        send("POST", "/books", "{\"title\":\"Emma\",\"author\":\"Jane Austen\"}");
        send("POST", "/books", "{\"title\":\"Children of Dune\",\"author\":\"frank herbert\"}");

        JsonNode all = json(send("GET", "/books", null));
        assertEquals(3, all.size());

        JsonNode herbert = json(send("GET", "/books?author=Frank%20Herbert", null));
        assertEquals(2, herbert.size());
        for (JsonNode book : herbert) {
            assertTrue(book.get("author").asText().equalsIgnoreCase("Frank Herbert"));
        }

        assertEquals(0, json(send("GET", "/books?author=Nobody", null)).size());
    }

    @Test
    void updateReplacesFieldsAndDeleteRemovesBook() throws Exception {
        long id = json(send("POST", "/books", "{\"title\":\"Old\",\"author\":\"A\"}")).get("id").asLong();

        HttpResponse<String> updated = send("PUT", "/books/" + id,
                "{\"title\":\"New\",\"author\":\"B\",\"year\":1999}");
        assertEquals(200, updated.statusCode());
        assertEquals("New", json(updated).get("title").asText());
        assertEquals(1999, json(updated).get("year").asInt());
        assertTrue(json(updated).get("isbn").isNull());

        assertEquals(204, send("DELETE", "/books/" + id, null).statusCode());
        assertEquals(404, send("GET", "/books/" + id, null).statusCode());
        assertEquals(404, send("DELETE", "/books/" + id, null).statusCode());
    }

    @Test
    void unknownIdsReturnNotFoundAndBadIdsReturnBadRequest() throws Exception {
        assertEquals(404, send("GET", "/books/9999", null).statusCode());
        assertEquals(404, send("PUT", "/books/9999", "{\"title\":\"T\",\"author\":\"A\"}").statusCode());
        assertEquals(400, send("GET", "/books/abc", null).statusCode());
        assertEquals(400, send("GET", "/books/0", null).statusCode());
    }

    @Test
    void healthReportsUp() throws Exception {
        HttpResponse<String> response = send("GET", "/health", null);
        assertEquals(200, response.statusCode());
        assertEquals("UP", json(response).get("status").asText());
    }

    @Test
    void unsupportedMethodsAndPathsAreRejected() throws Exception {
        HttpResponse<String> put = send("PUT", "/books", "{}");
        assertEquals(405, put.statusCode());
        assertEquals("GET, POST", put.headers().firstValue("Allow").orElseThrow());
        assertEquals(405, send("POST", "/health", "{}").statusCode());
        assertEquals(404, send("GET", "/nope", null).statusCode());
    }

    @Test
    void invalidYearAndIsbnAreRejected() throws Exception {
        HttpResponse<String> response = send("POST", "/books",
                "{\"title\":\"T\",\"author\":\"A\",\"year\":\"abc\",\"isbn\":\"123\"}");
        assertEquals(400, response.statusCode());
        String details = json(response).get("details").toString();
        assertTrue(details.contains("year must be an integer"));
        assertTrue(details.contains("isbn must be a valid ISBN-10 or ISBN-13"));
    }

    // ---- helpers ----

    private HttpResponse<String> send(String method, String path, String body) throws Exception {
        HttpRequest.BodyPublisher publisher = body == null
                ? HttpRequest.BodyPublishers.noBody()
                : HttpRequest.BodyPublishers.ofString(body, StandardCharsets.UTF_8);
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + path))
                .header("Content-Type", "application/json")
                .method(method, publisher)
                .build();
        return client.send(request, HttpResponse.BodyHandlers.ofString());
    }

    private static JsonNode json(HttpResponse<String> response) throws IOException {
        assertNotNull(response.body());
        assertFalse(response.body().isEmpty(), "expected a JSON body");
        return MAPPER.readTree(response.body());
    }
}
