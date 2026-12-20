import express, { NextFunction, Request, Response } from "express";
import { BookStore, type BookUpdate } from "./store";

type Body = Record<string, unknown>;

function isRecord(value: unknown): value is Body {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isValidYear(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value);
}

/** Validate a required-or-optional string field. Returns an error message or null. */
function checkString(body: Body, field: "title" | "author", required: boolean): string | null {
  const value = body[field];
  if (value === undefined) {
    return required ? `${field} is required` : null;
  }
  if (!isNonEmptyString(value)) return `${field} must be a non-empty string`;
  return null;
}

function checkOptionalYear(body: Body): string | null {
  if (body.year === undefined || body.year === null) return null;
  return isValidYear(body.year) ? null : "year must be an integer";
}

function checkOptionalIsbn(body: Body): string | null {
  if (body.isbn === undefined || body.isbn === null) return null;
  return isNonEmptyString(body.isbn) ? null : "isbn must be a non-empty string";
}

function parseId(raw: string): number | null {
  if (!/^\d+$/.test(raw)) return null;
  const id = Number(raw);
  return Number.isSafeInteger(id) ? id : null;
}

function sendValidationError(res: Response, errors: string[]): void {
  res.status(400).json({ error: errors.join("; ") });
}

export function createApp(store: BookStore): express.Express {
  const app = express();
  app.use(express.json());

  app.get("/health", (_req, res) => {
    res.json({ status: "ok" });
  });

  app.post("/books", (req, res) => {
    if (!isRecord(req.body)) {
      return sendValidationError(res, ["request body must be a JSON object"]);
    }
    const errors = [
      checkString(req.body, "title", true),
      checkString(req.body, "author", true),
      checkOptionalYear(req.body),
      checkOptionalIsbn(req.body),
    ].filter((e): e is string => e !== null);
    if (errors.length > 0) return sendValidationError(res, errors);

    const book = store.create({
      title: (req.body.title as string).trim(),
      author: (req.body.author as string).trim(),
      year: (req.body.year as number | null | undefined) ?? null,
      isbn: (req.body.isbn as string | null | undefined)?.trim() ?? null,
    });
    return res.status(201).json(book);
  });

  app.get("/books", (req, res) => {
    const author = typeof req.query.author === "string" ? req.query.author : undefined;
    res.json(store.list(author));
  });

  app.get("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    const book = id === null ? undefined : store.get(id);
    if (!book) return res.status(404).json({ error: "Book not found" });
    return res.json(book);
  });

  app.put("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(404).json({ error: "Book not found" });
    if (!isRecord(req.body)) {
      return sendValidationError(res, ["request body must be a JSON object"]);
    }
    const errors = [
      checkString(req.body, "title", false),
      checkString(req.body, "author", false),
      checkOptionalYear(req.body),
      checkOptionalIsbn(req.body),
    ].filter((e): e is string => e !== null);
    if (errors.length > 0) return sendValidationError(res, errors);

    const patch: BookUpdate = {};
    if (req.body.title !== undefined) patch.title = (req.body.title as string).trim();
    if (req.body.author !== undefined) patch.author = (req.body.author as string).trim();
    if (req.body.year !== undefined) patch.year = req.body.year as number | null;
    if (req.body.isbn !== undefined) patch.isbn = req.body.isbn === null ? null : (req.body.isbn as string).trim();
    if (Object.keys(patch).length === 0) {
      return sendValidationError(res, ["at least one field must be provided"]);
    }

    const book = store.update(id, patch);
    if (!book) return res.status(404).json({ error: "Book not found" });
    return res.json(book);
  });

  app.delete("/books/:id", (req, res) => {
    const id = parseId(req.params.id);
    if (id === null || !store.delete(id)) {
      return res.status(404).json({ error: "Book not found" });
    }
    return res.status(204).end();
  });

  // Malformed JSON bodies (from express.json) -> 400, not Express's HTML page.
  app.use((err: Error & { status?: number }, _req: Request, res: Response, next: NextFunction) => {
    if (err.status === 400 || (err as { type?: string }).type === "entity.parse.failed") {
      return res.status(400).json({ error: "Invalid JSON body" });
    }
    return next(err);
  });

  // Fallbacks: unknown routes and unexpected errors.
  app.use((_req, res) => res.status(404).json({ error: "Not found" }));
  app.use((err: Error, _req: Request, res: Response, _next: NextFunction) => {
    console.error(err);
    res.status(500).json({ error: "Internal server error" });
  });

  return app;
}
