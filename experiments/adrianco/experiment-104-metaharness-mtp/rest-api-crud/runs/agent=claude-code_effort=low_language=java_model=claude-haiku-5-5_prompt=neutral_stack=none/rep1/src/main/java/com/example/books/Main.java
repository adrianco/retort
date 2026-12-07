package com.example.books;

/**
 * Entry point. Environment variables:
 * <ul>
 *   <li>{@code PORT} – listen port (default 8080)</li>
 *   <li>{@code DB_PATH} – SQLite file path (default {@code books.db})</li>
 * </ul>
 */
public final class Main {

    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(System.getenv().getOrDefault("PORT", "8080"));
        String dbPath = System.getenv().getOrDefault("DB_PATH", "books.db");

        BookRepository repo = new BookRepository("jdbc:sqlite:" + dbPath);
        var server = BookServer.create(repo, port);
        server.start();
        System.out.println("Book API listening on http://127.0.0.1:" + port + " (db: " + dbPath + ")");

        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            server.stop(0);
            try {
                repo.close();
            } catch (Exception ignored) {
                // shutting down
            }
        }));
    }
}
