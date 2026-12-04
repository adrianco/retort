import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { startServer } from "./server.js";

const port = Number(process.env.PORT ?? 3000);
const dbPath = process.env.DB_PATH ?? "data/books.db";
if (dbPath !== ":memory:") mkdirSync(dirname(dbPath), { recursive: true });

const { server, repo } = startServer({ port, dbPath });
server.on("listening", () => console.log(`Book API listening on port ${port}`));

const shutdown = () => {
  server.close(() => {
    repo.close();
    process.exit(0);
  });
};
process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);
