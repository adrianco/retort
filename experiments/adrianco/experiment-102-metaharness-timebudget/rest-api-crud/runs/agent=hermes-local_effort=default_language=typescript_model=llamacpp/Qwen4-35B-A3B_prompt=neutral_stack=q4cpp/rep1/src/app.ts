import express, { type NextFunction, type Request, type Response } from "express";
import { type BookInput, type BookStore } from "./db.ts";

interface ValidationIssue {
  field: string;
  message: string;
}

interface ValidationResult {
  value?: BookInput;
  issues: ValidationIssue[];
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * Validate a book payload. `title` and `author` are required non-empty
 * strings; `year` (if given) must be an integer; `isbn` (if given) must be
 * a non-empty string. Unknown fields are ignored.
 */
function validateBookBody(body: unknown): ValidationResult {
  if (!isPlainObject(body)) {
    return { issues: [{ field: "(body)", message: "request body must be a JSON object" }] };
  }

  const issues: ValidationIssue[] = [];

  if (body["title"] === undefined || body["title"] === null || body["title"] === "") {
    issues.push({ field: "title", message: "title is required" });
  } else if (typeof body["title"] !== "string" || body["title"].trim() === "") {
    issues.push({ field: "title", message: "title must be a non-empty string" });
  }

  if (body["author"] === undefined || body["author"] === null || body["author"] === "") {
    issues.push({ field: "author", message: "author is required" });
  } else if (typeof body["author"] !== "string" || body["author"].trim() === "") {
    issues.push({ field: "author", message: "author must be a non-empty string" });
  }

  if (body["year"] !== undefined && body["year"] !== null) {
    if (typeof body["year"] !== "number" || !Number.isInteger(body["year"])) {
      issues.push({ field: "year", message: "year must be an integer" });
    }
  }

  if (body["isbn"] !== undefined && body["isbn"] !== null) {
    if (typeof body["isbn"] !== "string" || body["isbn"].trim() === "") {
      issues.push({ field: "isbn", message: "isbn must be a non-empty string" });
    }
  }

  if (issues.length > 0) return { issues };

  return {
    value: {
      title: (body["title"] as string).trim(),
      author: (body["author"] as string).trim(),
      year: body["year"] === undefined || body["year"] === null ? null : (body["year"] as number),
      isbn: body["isbn"] === undefined || body["isbn"] === null ? null : (body["isbn"] as string).trim(),
    },
    issues: [],
  };
}

/** Parse a route id parameter; returns null when it is not a positive integer. */
function parseId(raw: string | string[] | undefined): number | null {
  if (typeof raw !== "string" || !/^\d+$/.test(raw)) return null;
  const id = Number(raw);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/**
 * Build the Express app around an injected BookStore, so tests can run
 * the full HTTP stack against an isolated (in-memory or temp-file) database.
 */
export function createApp(store: BookStore) {
  const app = express();
  app.use(express.json());

  app.get("/health", (_req: Request, res: Response) => {
    res.status(200).json({ status: "ok" });
  });

  app.get("/books", (req: Request, res: Response) => {
    const author = typeof req.query["author"] === "string" ? (req.query["author"] as string) : undefined;
    res.status(200).json(store.list(author));
  });

  app.post("/books", (req: Request, res: Response) => {
    const { value, issues } = validateBookBody(req.body);
    if (!value) {
      res.status(400).json({ error: "validation failed", details: issues });
      return;
    }
    const book = store.create(value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  app.get("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params["id"]);
    if (id === null) {
      res.status(400).json({ error: "invalid book id" });
      return;
    }
    const book = store.get(id);
    if (!book) {
      res.status(404).json({ error: "book not found" });
      return;
    }
    res.status(200).json(book);
  });

  app.put("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params["id"]);
    if (id === null) {
      res.status(400).json({ error: "invalid book id" });
      return;
    }
    const { value, issues } = validateBookBody(req.body);
    if (!value) {
      res.status(400).json({ error: "validation failed", details: issues });
      return;
    }
    const book = store.update(id, value);
    if (!book) {
      res.status(404).json({ error: "book not found" });
      return;
    }
    res.status(200).json(book);
  });

  app.delete("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params["id"]);
    if (id === null) {
      res.status(400).json({ error: "invalid book id" });
      return;
    }
    if (!store.delete(id)) {
      res.status(404).json({ error: "book not found" });
      return;
    }
    res.status(204).end();
  });

  // Unknown routes -> JSON 404.
  app.use((_req: Request, res: Response) => {
    res.status(404).json({ error: "not found" });
  });

  // Error handler: malformed JSON bodies become 400; anything else 500.
  app.use((err: Error & { type?: string }, _req: Request, res: Response, _next: NextFunction) => {
    if (err instanceof SyntaxError || err.type === "entity.parse.failed") {
      res.status(400).json({ error: "malformed JSON body" });
      return;
    }
    console.error(err);
    res.status(500).json({ error: "internal server error" });
  });

  return app;
}