import express, { type ErrorRequestHandler, type Request, type Response } from "express";
import { BookRepository, DuplicateIsbnError } from "./db.js";
import { parseId, validateBookInput } from "./validation.js";

/** Builds the Express application. The repository is injected so tests can use an in-memory DB. */
export function createApp(repo: BookRepository): express.Express {
  const app = express();
  app.disable("x-powered-by");
  app.use(express.json({ limit: "100kb" }));

  app.get("/health", (_req, res) => {
    let dbOk = false;
    try {
      dbOk = repo.ping();
    } catch {
      dbOk = false;
    }
    res.status(dbOk ? 200 : 503).json({
      status: dbOk ? "ok" : "error",
      database: dbOk ? "ok" : "unavailable",
      uptime: process.uptime(),
    });
  });

  app.get("/books", (req, res) => {
    const { author } = req.query;
    if (author !== undefined && typeof author !== "string") {
      res.status(400).json({ error: "author query parameter must be a single string" });
      return;
    }
    res.status(200).json(repo.list({ author: author?.trim() }));
  });

  app.post("/books", (req, res) => {
    const result = validateBookInput(req.body);
    if (!result.ok) {
      res.status(400).json({ error: "Validation failed", details: result.errors });
      return;
    }
    const book = repo.create(result.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  const withId = (req: Request, res: Response): number | null => {
    const id = parseId(String(req.params.id));
    if (id === null) {
      res.status(400).json({ error: "id must be a positive integer" });
    }
    return id;
  };

  app.get("/books/:id", (req, res) => {
    const id = withId(req, res);
    if (id === null) return;
    const book = repo.get(id);
    if (!book) {
      res.status(404).json({ error: `Book ${id} not found` });
      return;
    }
    res.status(200).json(book);
  });

  app.put("/books/:id", (req, res) => {
    const id = withId(req, res);
    if (id === null) return;
    const result = validateBookInput(req.body);
    if (!result.ok) {
      res.status(400).json({ error: "Validation failed", details: result.errors });
      return;
    }
    const book = repo.update(id, result.value);
    if (!book) {
      res.status(404).json({ error: `Book ${id} not found` });
      return;
    }
    res.status(200).json(book);
  });

  app.delete("/books/:id", (req, res) => {
    const id = withId(req, res);
    if (id === null) return;
    if (!repo.delete(id)) {
      res.status(404).json({ error: `Book ${id} not found` });
      return;
    }
    res.status(204).end();
  });

  app.use((_req, res) => {
    res.status(404).json({ error: "Not found" });
  });

  const errorHandler: ErrorRequestHandler = (err, _req, res, _next) => {
    if (err instanceof DuplicateIsbnError) {
      res.status(409).json({ error: err.message });
      return;
    }
    // Errors from body-parser (malformed JSON, payload too large, etc.) carry a status.
    const status = typeof err?.status === "number" ? err.status : 500;
    if (status >= 400 && status < 500) {
      const message = err?.type === "entity.parse.failed" ? "Malformed JSON body" : err.message;
      res.status(status).json({ error: message });
      return;
    }
    console.error(err);
    res.status(500).json({ error: "Internal server error" });
  };
  app.use(errorHandler);

  return app;
}
