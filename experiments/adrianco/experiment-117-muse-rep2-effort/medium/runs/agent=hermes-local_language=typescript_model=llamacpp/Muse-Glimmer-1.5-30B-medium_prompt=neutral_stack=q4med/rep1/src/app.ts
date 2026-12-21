import express, { type Express, type NextFunction, type Request, type Response } from "express";
import type { BookStore } from "./store";

type Body = Record<string, unknown>;

export function createApp(store: BookStore): Express {
  const app = express();
  app.use(express.json());

  app.get("/health", (_req: Request, res: Response) => {
    res.status(200).json({ status: "ok" });
  });

  app.post("/books", (req: Request, res: Response) => {
    const validation = validateBody(req.body, { requireTitleAndAuthor: true });
    if (!validation.ok) return res.status(400).json({ error: validation.error });
    const { title, author, year, isbn } = validation.value;
    if (title === undefined || author === undefined) {
      return res.status(400).json({ error: "title and author are required" });
    }
    const book = store.create({ title, author, year: year ?? null, isbn: isbn ?? null });
    res.status(201).json(book);
  });

  app.get("/books", (req: Request, res: Response) => {
    const author = typeof req.query.author === "string" && req.query.author !== "" ? req.query.author : undefined;
    res.status(200).json(store.list(author));
  });

  app.get("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(404).json({ error: "Book not found" });
    const book = store.getById(id);
    if (!book) return res.status(404).json({ error: "Book not found" });
    res.status(200).json(book);
  });

  app.put("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null) return res.status(404).json({ error: "Book not found" });
    const validation = validateBody(req.body, { requireTitleAndAuthor: false });
    if (!validation.ok) return res.status(400).json({ error: validation.error });
    // Only fields actually present in the request are changed (partial update),
    // so a PUT carrying the full representation behaves like a replacement.
    const patch: Record<string, unknown> = {};
    for (const key of ["title", "author", "year", "isbn"] as const) {
      if (req.body && typeof req.body === "object" && key in (req.body as Body)) patch[key] = validation.value[key];
    }
    const updated = store.update(id, patch as never);
    if (!updated) return res.status(404).json({ error: "Book not found" });
    res.status(200).json(updated);
  });

  app.delete("/books/:id", (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null || !store.delete(id)) return res.status(404).json({ error: "Book not found" });
    res.status(204).end();
  });

  // Malformed JSON from express.json() and any unexpected errors -> JSON, not HTML.
  app.use((err: Error & { status?: number; type?: string }, _req: Request, res: Response, _next: NextFunction) => {
    if (err.type === "entity.parse.failed" || err instanceof SyntaxError) {
      return res.status(400).json({ error: "Invalid JSON body" });
    }
    console.error(err);
    res.status(err.status && err.status < 500 ? err.status : 500).json({ error: "Internal server error" });
  });

  app.use((_req: Request, res: Response) => res.status(404).json({ error: "Not found" }));

  return app;
}

function parseId(raw: string | string[]): number | null {
  const value = Array.isArray(raw) ? raw[0] : raw;
  if (value === undefined || !/^\d+$/.test(value)) return null;
  const id = Number(value);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

type Validated = { title?: string; author?: string; year?: number | null; isbn?: string | null };

function validateBody(
  body: unknown,
  opts: { requireTitleAndAuthor: boolean },
): { ok: true; value: Validated } | { ok: false; error: string } {
  if (body === null || typeof body !== "object" || Array.isArray(body)) {
    return { ok: false, error: "Request body must be a JSON object" };
  }
  const input = body as Body;
  const value: Validated = {};

  for (const field of ["title", "author"] as const) {
    const raw = input[field];
    if (raw === undefined) {
      if (opts.requireTitleAndAuthor) return { ok: false, error: `${field} is required` };
      continue;
    }
    if (typeof raw !== "string" || raw.trim() === "") {
      return { ok: false, error: `${field} must be a non-empty string` };
    }
    value[field] = raw.trim();
  }

  if ("year" in input && input.year !== undefined) {
    if (input.year === null) value.year = null;
    else if (typeof input.year !== "number" || !Number.isInteger(input.year)) {
      return { ok: false, error: "year must be an integer" };
    } else value.year = input.year;
  }

  if ("isbn" in input && input.isbn !== undefined) {
    if (input.isbn === null) value.isbn = null;
    else if (typeof input.isbn !== "string" || input.isbn.trim() === "") {
      return { ok: false, error: "isbn must be a non-empty string" };
    } else value.isbn = input.isbn.trim();
  }

  return { ok: true, value };
}
