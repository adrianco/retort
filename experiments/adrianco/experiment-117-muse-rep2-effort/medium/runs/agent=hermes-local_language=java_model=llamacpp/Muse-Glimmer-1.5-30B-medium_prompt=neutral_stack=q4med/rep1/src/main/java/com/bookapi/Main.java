package com.bookapi;

import java.io.IOException;
import java.nio.file.Path;

/**
 * Entry point. Configuration via environment variables:
 *   PORT     listen port (default 8080)
 *   BOOKS_DB SQLite file path (default books.db)
 */
public class Main {
    public static void main(String[] args) throws IOException {
        int port = Integer.parseInt(System.getenv().getOrDefault("PORT", "8080"));
        Path dbPath = Path.of(System.getenv().getOrDefault("BOOKS_DB", "books.db"));

        BookStore store = new BookStore(dbPath);
        BookApiServer server = new BookApiServer(store, port);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            server.close();
            store.close();
        }));
        server.start();
        System.out.println("Book API listening on http://127.0.0.1:" + server.port()
                + " (database: " + dbPath.toAbsolutePath() + ")");
    }
}
