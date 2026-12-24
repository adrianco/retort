import express, {
  type ErrorRequestHandler,
  type Express,
  type RequestHandler,
  type Response,
} from "express";
import type { BookRepository } from "./repository.js";
import { validateBook } from "./validation.js";

/** Parses a positive integer ID, or returns undefined if it is malformed. */
function parseId(raw: string): number | undefined {
  const id = Number(raw);
  return /^[1-9]\d*$/.test(raw) && Number.isSafeInteger(id) ? id : undefined;
}

function invalidId(res: Response): void {
  res.status(400).json({ error: "Book ID must be a positive integer" });
}

function bookNotFound(res: Response): void {
  res.status(404).json({ error: "Book not found" });
}

const requireJson: RequestHandler = (req, res, next) => {
  // req.is() is null when there is no body; that is left to validation.
  if (req.is("application/json") === false) {
    res.status(415).json({ error: "Content-Type must be application/json" });
    return;
  }
  next();
};

const handleError: ErrorRequestHandler = (error, _req, res, next) => {
  if (res.headersSent) {
    next(error);
    return;
  }
  const status: unknown = error?.status;
  if (typeof status === "number" && status >= 400 && status < 500) {
    let message = "Bad request";
    if (error.type === "entity.parse.failed") message = "Malformed JSON";
    else if (error.expose) message = error.message;
    res.status(status).json({ error: message });
    return;
  }
  console.error(error);
  res.status(500).json({ error: "Internal server error" });
};

export function createApp(books: BookRepository): Express {
  const app = express();
  app.disable("x-powered-by");

  const parseJson = express.json();

  app.get("/health", (_req, res) => {
    try {
      books.ping();
      res.json({ status: "ok" });
    } catch (error) {
      console.error(error);
      res.status(503).json({ status: "unavailable" });
    }
  });

  app.post("/books", requireJson, parseJson, (req, res) => {
    const result = validateBook(req.body);
    if (!result.ok) {
      res.status(400).json({ error: "Validation failed", details: result.errors });
      return;
    }
    const book = books.create(result.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  app.get("/books", (req, res) => {
    const { author } = req.query;
    if (author !== undefined && typeof author !== "string") {
      res.status(400).json({ error: "author filter may only be given once" });
      return;
    }
    // A blank filter (?author=) means no filter.
    res.json(books.list(author?.trim() || undefined));
  });

  app.get("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === undefined) return invalidId(res);
    const book = books.get(id);
    if (!book) return bookNotFound(res);
    res.json(book);
  });

  app.put<{ id: string }>("/books/:id", requireJson, parseJson, (req, res) => {
    const id = parseId(req.params.id);
    if (id === undefined) return invalidId(res);
    const result = validateBook(req.body);
    if (!result.ok) {
      res.status(400).json({ error: "Validation failed", details: result.errors });
      return;
    }
    const book = books.update(id, result.value);
    if (!book) return bookNotFound(res);
    res.json(book);
  });

  app.delete("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === undefined) return invalidId(res);
    if (!books.delete(id)) return bookNotFound(res);
    res.status(204).end();
  });

  app.use((_req, res) => {
    res.status(404).json({ error: "Not found" });
  });
  app.use(handleError);

  return app;
}
