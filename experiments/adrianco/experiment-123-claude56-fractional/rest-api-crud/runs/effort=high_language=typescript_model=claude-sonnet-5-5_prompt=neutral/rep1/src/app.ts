import express, { type NextFunction, type Request, type Response } from "express";
import { BookStore } from "./db.js";
import { validateBook } from "./validation.js";

function parseId(raw: string): number | null {
  return /^[1-9]\d{0,14}$/.test(raw) ? Number(raw) : null;
}

export function createApp(store: BookStore = new BookStore()) {
  const app = express();
  app.use(express.json());

  app.get("/health", (_req, res) => {
    res.json({ status: "ok" });
  });

  app.post("/books", (req, res) => {
    const v = validateBook(req.body);
    if (!v.ok) return res.status(400).json({ error: "Validation failed", details: v.errors });
    const book = store.create(v.value);
    res.status(201).set("Location", `/books/${book.id}`).json(book);
  });

  app.get("/books", (req, res) => {
    const a = req.query.author;
    if (a !== undefined && typeof a !== "string") {
      return res.status(400).json({ error: "author must be a single string" });
    }
    res.json(store.list(a));
  });

  app.get("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(400).json({ error: "Invalid book id" });
    const book = store.get(id);
    if (!book) return res.status(404).json({ error: "Book not found" });
    res.json(book);
  });

  app.put("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(400).json({ error: "Invalid book id" });
    const existing = store.get(id);
    if (!existing) return res.status(404).json({ error: "Book not found" });
    const v = validateBook(req.body, existing);
    if (!v.ok) return res.status(400).json({ error: "Validation failed", details: v.errors });
    res.json(store.update(id, v.value));
  });

  app.delete("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(400).json({ error: "Invalid book id" });
    if (!store.delete(id)) return res.status(404).json({ error: "Book not found" });
    res.status(204).end();
  });

  app.use((_req, res) => {
    res.status(404).json({ error: "Not found" });
  });

  // eslint-disable-next-line @typescript-eslint/no-unused-vars
  app.use((err: any, _req: Request, res: Response, _next: NextFunction) => {
    if (err?.type === "entity.parse.failed") return res.status(400).json({ error: "Malformed JSON body" });
    if (err?.status && err.status < 500) return res.status(err.status).json({ error: err.message });
    console.error(err);
    res.status(500).json({ error: "Internal server error" });
  });

  return app;
}
