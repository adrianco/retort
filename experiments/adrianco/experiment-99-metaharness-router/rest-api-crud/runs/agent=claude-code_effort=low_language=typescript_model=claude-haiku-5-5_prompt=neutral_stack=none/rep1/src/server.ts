import { createServer, type Server } from "node:http";
import { createRequestHandler } from "./app.js";
import { BookRepository } from "./db.js";

export function startServer(opts: { port: number; host?: string; dbPath?: string }): {
  server: Server;
  repo: BookRepository;
} {
  const repo = new BookRepository(opts.dbPath ?? process.env.DB_PATH ?? "data/books.db");
  const server = createServer(createRequestHandler(repo));
  server.listen(opts.port, opts.host ?? "0.0.0.0");
  return { server, repo };
}
