package com.example.bookapi;

import io.javalin.Javalin;

import java.sql.SQLException;

/**
 * Entry point: wires the repository and controller together and starts the
 * embedded Jetty server via Javalin.
 *
 * <p>Configuration (environment variable or matching -D system property):
 * <ul>
 *   <li>{@code PORT} — HTTP port, default 8080</li>
 *   <li>{@code BOOKS_DB_PATH} — SQLite file path, default {@code books.db} in the working directory</li>
 * </ul>
 */
public final class Main {

    private Main() {
    }

    public static void main(String[] args) throws SQLException {
        int port = configInt("PORT", 8080);
        String dbPath = configString("BOOKS_DB_PATH", "books.db");

        BookRepository repository = new BookRepository("jdbc:sqlite:" + dbPath);
        Javalin app = Javalin.create();
        new BookController(repository).register(app);
        app.start(port);

        System.out.println("Book API listening on http://localhost:" + app.port());
        System.out.println("Storing books in SQLite database: " + dbPath);

        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            app.stop();
            try {
                repository.close();
            } catch (SQLException e) {
                System.err.println("Failed to close database: " + e.getMessage());
            }
        }));
    }

    private static String configString(String name, String defaultValue) {
        String value = System.getenv(name);
        if (value == null || value.isBlank()) {
            value = System.getProperty(name);
        }
        return (value == null || value.isBlank()) ? defaultValue : value.trim();
    }

    private static int configInt(String name, int defaultValue) {
        String value = configString(name, String.valueOf(defaultValue));
        try {
            return Integer.parseInt(value);
        } catch (NumberFormatException e) {
            System.err.println("Invalid " + name + " value '" + value + "', using " + defaultValue);
            return defaultValue;
        }
    }
}