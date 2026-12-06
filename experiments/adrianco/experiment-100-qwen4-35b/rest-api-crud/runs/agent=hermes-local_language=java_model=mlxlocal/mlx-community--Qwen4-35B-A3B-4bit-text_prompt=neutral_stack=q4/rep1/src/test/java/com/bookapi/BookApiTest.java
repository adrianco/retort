package com.bookapi;

import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.DeserializationFeature;
import io.javalin.Javalin;
import io.javalin.json.JavalinJackson;
import org.junit.jupiter.api.*;
import static org.junit.jupiter.api.Assertions.*;

import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;

/**
 * Integration tests for the Book API.
 */
@TestMethodOrder(MethodOrderer.OrderAnnotation.class)
public class BookApiTest {
    private static Javalin app;
    private static String baseUrl;
    private static BookRepository repository;
    private static ObjectMapper mapper;
    private static String testDbUrl;

    @BeforeAll
    public static void setup() {
        // Use a temporary file-based database for tests
        testDbUrl = "jdbc:sqlite:test_books.db";
        
        // Initialize repository
        repository = new BookRepository(testDbUrl);
        repository.initSchema();
        
        // Configure Jackson
        mapper = new ObjectMapper();
        mapper.configure(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES, false);
        
        // Start test server
        app = Javalin.create(config -> {
            config.jsonMapper(new JavalinJackson(mapper));
        });
        
        // Register routes
        BookController controller = new BookController(repository);
        
        app.get("/health", ctx -> {
            ctx.status(200);
            ctx.json(new App.HealthResponse("UP", "OK"));
        });
        
        app.get("/books", ctx -> controller.list(ctx));
        app.get("/books/{id}", ctx -> controller.getById(ctx));
        app.post("/books", ctx -> controller.create(ctx));
        app.put("/books/{id}", ctx -> controller.update(ctx));
        app.delete("/books/{id}", ctx -> controller.delete(ctx));
        
        app.start(0); // Start on random port
        baseUrl = "http://localhost:" + app.port();
        
        System.out.println("Test server started on " + baseUrl);
    }

    @AfterAll
    public static void teardown() {
        if (app != null) {
            app.stop();
        }
        // Clean up test database
        try {
            java.nio.file.Files.delete(java.nio.file.Paths.get("test_books.db"));
        } catch (Exception e) {
            // Ignore if file doesn't exist
        }
    }

    @Test
    @Order(1)
    public void testHealthEndpoint() throws Exception {
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/health"))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(200, response.statusCode(), "Health check should return 200");
        assertTrue(response.body().contains("UP"), "Response should contain 'UP'");
    }

    @Test
    @Order(2)
    public void testCreateBook() throws Exception {
        // Create a new book
        String requestJson = """
            {
                "title": "Test Book",
                "author": "Test Author",
                "year": 2024,
                "isbn": "123-456789-012"
            }
            """;
        
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(requestJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(201, response.statusCode(), "Should return 201 on create");
        assertTrue(response.body().contains("Test Book"), "Response should contain book title");
        assertTrue(response.body().contains("123-456789-012"), "Response should contain ISBN");
        
        // Parse response to get ID
        var created = mapper.readValue(response.body(), Book.class);
        assertNotNull(created.getId(), "Book should have an ID");
        assertEquals("Test Book", created.getTitle());
        assertEquals("Test Author", created.getAuthor());
    }

    @Test
    @Order(3)
    public void testListBooks() throws Exception {
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(200, response.statusCode(), "Should return 200");
        assertTrue(response.body().startsWith("["), "Response should be a JSON array");
        
        @SuppressWarnings("unchecked")
        List<Book> books = (List<Book>) mapper.readValue(response.body(), 
            mapper.getTypeFactory().constructCollectionType(List.class, Book.class));
        
        assertTrue(books.size() > 0, "Should have at least one book");
        assertTrue(books.stream().anyMatch(b -> "Test Book".equals(b.getTitle())),
            "Should contain the created book");
    }

    @Test
    @Order(4)
    public void testGetBookById() throws Exception {
        // First, create a book
        String createJson = """
            {
                "title": "Get Test Book",
                "author": "Get Test Author",
                "year": 2023,
                "isbn": "987-654321-000"
            }
            """;
        
        var createResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(createJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        var created = mapper.readValue(createResponse.body(), Book.class);
        
        // Now get it by ID
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books/" + created.getId()))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(200, response.statusCode(), "Should return 200");
        
        var found = mapper.readValue(response.body(), Book.class);
        assertEquals(created.getId(), found.getId());
        assertEquals("Get Test Book", found.getTitle());
        assertEquals("Get Test Author", found.getAuthor());
    }

    @Test
    @Order(5)
    public void testUpdateBook() throws Exception {
        // First, create a book
        String createJson = """
            {
                "title": "Update Test Book",
                "author": "Update Test Author",
                "year": 2024,
                "isbn": "111-222333-000"
            }
            """;
        
        var createResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(createJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        var created = mapper.readValue(createResponse.body(), Book.class);
        
        // Update the book
        String updateJson = """
            {
                "title": "Updated Book Title",
                "author": "Updated Author",
                "year": 2025,
                "isbn": "111-222333-000"
            }
            """;
        
        var updateResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books/" + created.getId()))
                    .header("Content-Type", "application/json")
                    .PUT(java.net.http.HttpRequest.BodyPublishers.ofString(updateJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(200, updateResponse.statusCode(), "Should return 200 on update");
        
        var updated = mapper.readValue(updateResponse.body(), Book.class);
        assertEquals("Updated Book Title", updated.getTitle());
        assertEquals("Updated Author", updated.getAuthor());
        assertEquals(2025, updated.getYear());
    }

    @Test
    @Order(6)
    public void testDeleteBook() throws Exception {
        // First, create a book
        String createJson = """
            {
                "title": "Delete Test Book",
                "author": "Delete Test Author",
                "year": 2024,
                "isbn": "999-888777-000"
            }
            """;
        
        var createResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(createJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        var created = mapper.readValue(createResponse.body(), Book.class);
        
        // Delete the book
        var deleteResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books/" + created.getId()))
                    .DELETE()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(204, deleteResponse.statusCode(), "Should return 204 on delete");
        
        // Try to get the deleted book
        var getResponse = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books/" + created.getId()))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(404, getResponse.statusCode(), "Should return 404 after delete");
    }

    @Test
    @Order(7)
    public void testCreateBookMissingTitle() throws Exception {
        String requestJson = """
            {
                "author": "Some Author"
            }
            """;
        
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(requestJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(400, response.statusCode(), "Should return 400 when title is missing");
        assertTrue(response.body().toLowerCase().contains("title"),
            "Error message should mention title");
    }

    @Test
    @Order(8)
    public void testCreateBookMissingAuthor() throws Exception {
        String requestJson = """
            {
                "title": "Some Book"
            }
            """;
        
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(requestJson))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(400, response.statusCode(), "Should return 400 when author is missing");
        assertTrue(response.body().toLowerCase().contains("author"),
            "Error message should mention author");
    }

    @Test
    @Order(9)
    public void testGetNonexistentBook() throws Exception {
        var response = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books/99999"))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(404, response.statusCode(), "Should return 404 for nonexistent book");
    }

    @Test
    @Order(10)
    public void testFilterByAuthor() throws Exception {
        // Create two books by different authors
        String book1Json = """
            {
                "title": "Author Filter Test 1",
                "author": "Test Author One",
                "year": 2024,
                "isbn": "123-111222-000"
            }
            """;
        
        String book2Json = """
            {
                "title": "Author Filter Test 2",
                "author": "Test Author Two",
                "year": 2023,
                "isbn": "123-333444-000"
            }
            """;
        
        java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(book1Json))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(book2Json))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        // Filter by first author
        var response1 = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books?author=Test+Author+One"))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(200, response1.statusCode(), "Should return 200");
        
        @SuppressWarnings("unchecked")
        List<Book> books1 = (List<Book>) mapper.readValue(response1.body(), 
            mapper.getTypeFactory().constructCollectionType(List.class, Book.class));
        
        assertTrue(books1.stream().allMatch(b -> "Test Author One".equals(b.getAuthor())),
            "All books should be by Test Author One");
        assertTrue(books1.stream().anyMatch(b -> "Author Filter Test 1".equals(b.getTitle())),
            "Should contain the first book");
        
        // Filter by second author - should not contain first book
        var response2 = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books?author=Test+Author+Two"))
                    .GET()
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        @SuppressWarnings("unchecked")
        List<Book> books2 = (List<Book>) mapper.readValue(response2.body(), 
            mapper.getTypeFactory().constructCollectionType(List.class, Book.class));
        
        assertTrue(books2.stream().noneMatch(b -> "Author Filter Test 1".equals(b.getTitle())),
            "Should not contain filter test 1");
        assertTrue(books2.stream().anyMatch(b -> "Author Filter Test 2".equals(b.getTitle())),
            "Should contain filter test 2");
    }

    @Test
    @Order(11)
    public void testDuplicateIsbn() throws Exception {
        // Create first book
        String book1Json = """
            {
                "title": "Duplicate ISBN Test",
                "author": "Author One",
                "year": 2024,
                "isbn": "999-999999-000"
            }
            """;
        
        var response1 = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(book1Json))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(201, response1.statusCode(), "Should create first book");
        
        // Try to create book with same ISBN
        var response2 = java.net.http.HttpClient.newHttpClient()
            .send(
                java.net.http.HttpRequest.newBuilder()
                    .uri(java.net.URI.create(baseUrl + "/books"))
                    .header("Content-Type", "application/json")
                    .POST(java.net.http.HttpRequest.BodyPublishers.ofString(book1Json))
                    .build(),
                java.net.http.HttpResponse.BodyHandlers.ofString()
            );
        
        assertEquals(409, response2.statusCode(), "Should return 409 for duplicate ISBN");
    }
}