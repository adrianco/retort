import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { createApp } from "./app.js";
import { BookRepository } from "./repository.js";

const port = Number(process.env.PORT || 3000);
const host = process.env.HOST || "127.0.0.1";
const dbPath = process.env.DB_PATH || "books.db";

mkdirSync(dirname(dbPath), { recursive: true });
const books = new BookRepository(dbPath);

const server = createApp(books).listen(port, host, (error?: Error) => {
  if (error) {
    console.error(`Failed to start: ${error.message}`);
    books.close();
    process.exit(1);
  }
  console.log(`Book API listening on http://${host}:${port} (database: ${dbPath})`);
});

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => {
    server.close(() => books.close());
  });
}
