import express, { type ErrorRequestHandler, type Request, type Response } from "express";
import type { Store } from "./db.js";
import { validateBook } from "./validation.js";

export function createApp(store: Store) {
  const app = express();
  app.use(express.json());

  const notFound = (res: Response) => res.status(404).json({ error: "book not found" });

  // Returns undefined for anything that is not a positive integer ID.
  const parseId = (req: Request): number | undefined => {
    const raw = String(req.params.id);
    const id = Number(raw);
    return /^[1-9]\d*$/.test(raw) && Number.isSafeInteger(id) ? id : undefined;
  };

  app.get("/health", (_req, res) => {
    store.ping();
    res.json({ status: "ok" });
  });

  app.post("/books", (req, res) => {
    const result = validateBook(req.body);
    if (!result.ok) return void res.status(400).json({ errors: result.errors });
    const book = store.create(result.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  app.get("/books", (req, res) => {
    const { author } = req.query;
    if (author !== undefined && typeof author !== "string") {
      return void res.status(400).json({ error: "author filter must be a single value" });
    }
    res.json(store.list(author));
  });

  app.get("/books/:id", (req, res) => {
    const id = parseId(req);
    const book = id === undefined ? undefined : store.get(id);
    if (!book) return void notFound(res);
    res.json(book);
  });

  app.put("/books/:id", (req, res) => {
    const id = parseId(req);
    if (id === undefined || !store.get(id)) return void notFound(res);
    const result = validateBook(req.body);
    if (!result.ok) return void res.status(400).json({ errors: result.errors });
    res.json(store.update(id, result.value));
  });

  app.delete("/books/:id", (req, res) => {
    const id = parseId(req);
    if (id === undefined || !store.delete(id)) return void notFound(res);
    res.status(204).end();
  });

  app.use((_req, res) => {
    res.status(404).json({ error: "not found" });
  });

  const onError: ErrorRequestHandler = (err, _req, res, _next) => {
    // body-parser errors (malformed JSON, payload too large) carry a 4xx status.
    const status = typeof err.status === "number" ? err.status : 500;
    if (status >= 500) console.error(err);
    res.status(status).json({ error: status >= 500 ? "internal server error" : err.message });
  };
  app.use(onError);

  return app;
}
