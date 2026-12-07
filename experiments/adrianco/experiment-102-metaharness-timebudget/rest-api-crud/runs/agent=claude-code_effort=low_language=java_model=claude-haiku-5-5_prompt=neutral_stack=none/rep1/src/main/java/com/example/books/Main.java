package com.example.books;

/**
 * Entry point. Configuration via environment variables:
 * <ul>
 *   <li>{@code PORT} – HTTP port (default 8080)</li>
 *   <li>{@code BOOKS_DB} – path to the SQLite file (default {@code books.db})</li>
 * </ul>
 */
public final class Main {

    private Main() {
    }

    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(System.getenv().getOrDefault("PORT", "8080"));
        String dbPath = System.getenv().getOrDefault("BOOKS_DB", "books.db");

        BookRepository repository = new BookRepository("jdbc:sqlite:" + dbPath);
        BookApiServer server = new BookApiServer(repository, port);
        server.start();
        System.out.println("Book API listening on port " + server.getPort() + " (db: " + dbPath + ")");

        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            server.stop();
            repository.close();
        }));
    }
}
