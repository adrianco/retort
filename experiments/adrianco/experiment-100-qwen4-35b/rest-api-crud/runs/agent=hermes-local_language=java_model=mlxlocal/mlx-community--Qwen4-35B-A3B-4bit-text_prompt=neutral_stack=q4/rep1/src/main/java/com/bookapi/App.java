package com.bookapi;

import io.javalin.Javalin;
import io.javalin.json.JavalinJackson;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.DeserializationFeature;

/**
 * Main application entry point.
 */
public class App {
    private static final int DEFAULT_PORT = 7070;
    
    public static void main(String[] args) {
        int port = DEFAULT_PORT;
        
        // Allow port override via environment variable
        String portEnv = System.getenv("PORT");
        if (portEnv != null && !portEnv.isEmpty()) {
            try {
                port = Integer.parseInt(portEnv);
            } catch (NumberFormatException e) {
                System.err.println("Invalid PORT environment variable, using default: " + DEFAULT_PORT);
            }
        }
        
        // Allow database URL override
        String dbUrl = System.getenv("DB_URL");
        if (dbUrl == null || dbUrl.isEmpty()) {
            dbUrl = "jdbc:sqlite:books.db";
        }
        
        // Initialize database
        BookRepository repository = new BookRepository(dbUrl);
        repository.initSchema();
        
        // Create controller
        BookController controller = new BookController(repository);
        
        // Configure Jackson ObjectMapper
        ObjectMapper mapper = new ObjectMapper();
        mapper.configure(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES, false);
        
        // Start Javalin server
        Javalin app = Javalin.create(config -> {
            config.jsonMapper(new JavalinJackson(mapper));
        });
        
        // Health check endpoint
        app.get("/health", ctx -> {
            ctx.status(200);
            ctx.json(new HealthResponse("UP", "OK"));
        });
        
        // Book endpoints
        app.get("/books", ctx -> controller.list(ctx));
        app.get("/books/{id}", ctx -> controller.getById(ctx));
        app.post("/books", ctx -> controller.create(ctx));
        app.put("/books/{id}", ctx -> controller.update(ctx));
        app.delete("/books/{id}", ctx -> controller.delete(ctx));
        
        // Start server
        app.start(port);
        
        System.out.println("Book API started on port " + port);
        System.out.println("Database URL: " + dbUrl);
        System.out.println("Health check: http://localhost:" + port + "/health");
        System.out.println("Books endpoint: http://localhost:" + port + "/books");
    }
    
    /**
     * Health check response model.
     */
    public static class HealthResponse {
        private String status;
        private String message;

        public HealthResponse(String status, String message) {
            this.status = status;
            this.message = message;
        }

        public String getStatus() {
            return status;
        }

        public void setStatus(String status) {
            this.status = status;
        }

        public String getMessage() {
            return message;
        }

        public void setMessage(String message) {
            this.message = message;
        }
    }
}