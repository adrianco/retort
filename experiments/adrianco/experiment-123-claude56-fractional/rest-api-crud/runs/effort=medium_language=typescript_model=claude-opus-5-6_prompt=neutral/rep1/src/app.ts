import express, { type ErrorRequestHandler, type Express } from "express";
import type { BookInput, BookStore } from "./store.js";
import { validateBook } from "./validation.js";

class HttpError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly details?: string[],
  ) {
    super(message);
  }
}

function parseId(raw: string): number {
  const id = Number(raw);
  if (!/^\d+$/.test(raw) || !Number.isSafeInteger(id) || id < 1) {
    throw new HttpError(400, "Book id must be a positive integer");
  }
  return id;
}

function parseBook(body: unknown): BookInput {
  const result = validateBook(body);
  if (!result.ok) throw new HttpError(400, "Validation failed", result.details);
  return result.value;
}

function found<T>(value: T | undefined): T {
  if (value === undefined) throw new HttpError(404, "Book not found");
  return value;
}

export function createApp(store: BookStore): Express {
  const app = express();
  app.disable("x-powered-by");
  app.use(express.json());

  app.get("/health", (_req, res) => {
    try {
      store.ping();
      res.json({ status: "ok" });
    } catch (err) {
      console.error(err);
      res.status(503).json({ status: "unavailable" });
    }
  });

  app
    .route("/books")
    .get((req, res) => {
      const { author } = req.query;
      if (author !== undefined && typeof author !== "string") {
        throw new HttpError(400, "author must be given at most once");
      }
      res.json(store.list(author?.trim() || undefined));
    })
    .post((req, res) => {
      const book = store.create(parseBook(req.body));
      res.status(201).location(`/books/${book.id}`).json(book);
    });

  app
    .route("/books/:id")
    .get((req, res) => {
      res.json(found(store.get(parseId(req.params.id))));
    })
    .put((req, res) => {
      const id = parseId(req.params.id);
      res.json(found(store.update(id, parseBook(req.body))));
    })
    .delete((req, res) => {
      if (!store.delete(parseId(req.params.id))) throw new HttpError(404, "Book not found");
      res.status(204).end();
    });

  app.use(() => {
    throw new HttpError(404, "Route not found");
  });

  const handleError: ErrorRequestHandler = (err, _req, res, next) => {
    if (res.headersSent) return next(err);
    // Express and body-parser errors (e.g. malformed JSON) also carry a 4xx `status`.
    const status: unknown = err?.status;
    if (typeof status === "number" && status >= 400 && status < 500) {
      res.status(status).json({
        error: err.type === "entity.parse.failed" ? "Malformed JSON body" : err.message,
        ...(err instanceof HttpError && err.details ? { details: err.details } : {}),
      });
      return;
    }
    console.error(err);
    res.status(500).json({ error: "Internal server error" });
  };
  app.use(handleError);

  return app;
}
