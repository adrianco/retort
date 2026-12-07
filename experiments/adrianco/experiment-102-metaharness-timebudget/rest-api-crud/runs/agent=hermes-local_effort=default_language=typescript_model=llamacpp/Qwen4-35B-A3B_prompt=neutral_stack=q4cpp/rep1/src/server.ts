import { createApp } from "./app.ts";
import { BookStore } from "./db.ts";

const port = Number(process.env["PORT"] ?? 3000);
const dbPath = process.env["BOOKS_DB"] ?? "books.db";

const store = new BookStore(dbPath);
const app = createApp(store);

const server = app.listen(port, () => {
  console.log(`Book API listening on http://localhost:${port} (db: ${dbPath})`);
});

function shutdown(): void {
  server.close(() => {
    store.close();
    process.exit(0);
  });
}

process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);