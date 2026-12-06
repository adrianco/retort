/**
 * Express application factory for the book collection API.
 *
 * The app is built around an injected {@link BookStore} so tests can run it
 * against an in-memory database without touching the network or disk.
 */
import express, { type Request, type Response, type NextFunction } from 'express';
import { BookStore } from './store';
import type { Book, CreateBookInput, UpdateBookInput } from './types';

/** Result of parsing/validating a year value coming from a request body. */
type YearParse = { ok: true; value: number | null } | { ok: false; error: string };

/**
 * Coerce a raw `year` field into an integer or null.
 * - `null` / missing / empty-or-whitespace string  -> null (unset)
 * - integer number or numeric string               -> that integer
 * - anything else (fraction, boolean, object, ...)  -> invalid
 */
function parseYear(value: unknown): YearParse {
  if (value === null || value === undefined) {
    return { ok: true, value: null };
  }
  if (typeof value === 'number') {
    if (!Number.isInteger(value)) {
      return { ok: false, error: 'year must be an integer' };
    }
    return { ok: true, value };
  }
  if (typeof value === 'string') {
    const trimmed = value.trim();
    if (trimmed === '') {
      return { ok: true, value: null };
    }
    const parsed = Number(trimmed);
    if (!Number.isInteger(parsed)) {
      return { ok: false, error: 'year must be an integer' };
    }
    return { ok: true, value: parsed };
  }
  return { ok: false, error: 'year must be an integer' };
}

/** Coerce a raw `isbn` field into a string or null. */
function parseIsbn(value: unknown): { ok: true; value: string | null } | { ok: false; error: string } {
  if (value === null || value === undefined) {
    return { ok: true, value: null };
  }
  if (typeof value === 'string') {
    return { ok: true, value };
  }
  if (typeof value === 'number' && Number.isFinite(value)) {
    return { ok: true, value: String(value) };
  }
  return { ok: false, error: 'isbn must be a string' };
}

/** Trim and validate a required non-empty string field (title, author). */
function parseRequiredString(value: unknown, field: string): { ok: true; value: string } | { ok: false; error: string } {
  if (typeof value !== 'string' || value.trim() === '') {
    return { ok: false, error: `${field} is required and must be a non-empty string` };
  }
  return { ok: true, value: value.trim() };
}

export function createApp(store: BookStore): express.Express {
  const app = express();
  app.use(express.json());

  // ---- Health check ----------------------------------------------------
  app.get('/health', (_req: Request, res: Response) => {
    res.status(200).json({ status: 'ok' });
  });

  // ---- List books (with optional ?author= filter) ------------------------
  app.get('/books', (req: Request, res: Response) => {
    const raw = req.query['author'];
    let author: string | undefined;
    if (raw !== undefined) {
      if (Array.isArray(raw)) {
        author = raw.length > 0 ? String(raw[0]) : undefined;
      } else {
        author = String(raw);
      }
    }
    const books = store.list(author);
    res.status(200).json(books);
  });

  // ---- Create a book ---------------------------------------------------
  app.post('/books', (req: Request, res: Response) => {
    const body = req.body;
    if (typeof body !== 'object' || body === null || Array.isArray(body)) {
      return res.status(400).json({ error: 'request body must be a JSON object' });
    }

    const title = parseRequiredString(body['title'], 'title');
    if (!title.ok) {
      return res.status(400).json({ error: title.error });
    }
    const author = parseRequiredString(body['author'], 'author');
    if (!author.ok) {
      return res.status(400).json({ error: author.error });
    }

    let year: number | null = null;
    if (body['year'] !== undefined) {
      const parsed = parseYear(body['year']);
      if (!parsed.ok) {
        return res.status(400).json({ error: parsed.error });
      }
      year = parsed.value;
    }

    let isbn: string | null = null;
    if (body['isbn'] !== undefined) {
      const parsed = parseIsbn(body['isbn']);
      if (!parsed.ok) {
        return res.status(400).json({ error: parsed.error });
      }
      isbn = parsed.value;
    }

    const book = store.create({ title: title.value, author: author.value, year, isbn });
    res.status(201).json(book);
  });

  // ---- Read a single book ------------------------------------------------
  app.get('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params['id']);
    if (!id.ok) {
      return res.status(400).json({ error: id.error });
    }
    const book = store.get(id.value);
    if (!book) {
      return res.status(404).json({ error: 'book not found' });
    }
    res.status(200).json(book);
  });

  // ---- Update a book ----------------------------------------------------
  app.put('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params['id']);
    if (!id.ok) {
      return res.status(400).json({ error: id.error });
    }

    const body = req.body;
    if (typeof body !== 'object' || body === null || Array.isArray(body)) {
      return res.status(400).json({ error: 'request body must be a JSON object' });
    }

    const updates: UpdateBookInput = {};

    if (body['title'] !== undefined) {
      const title = parseRequiredString(body['title'], 'title');
      if (!title.ok) {
        return res.status(400).json({ error: title.error });
      }
      updates.title = title.value;
    }
    if (body['author'] !== undefined) {
      const author = parseRequiredString(body['author'], 'author');
      if (!author.ok) {
        return res.status(400).json({ error: author.error });
      }
      updates.author = author.value;
    }
    if (body['year'] !== undefined) {
      const parsed = parseYear(body['year']);
      if (!parsed.ok) {
        return res.status(400).json({ error: parsed.error });
      }
      updates.year = parsed.value;
    }
    if (body['isbn'] !== undefined) {
      const parsed = parseIsbn(body['isbn']);
      if (!parsed.ok) {
        return res.status(400).json({ error: parsed.error });
      }
      updates.isbn = parsed.value;
    }

    const book = store.update(id.value, updates);
    if (!book) {
      return res.status(404).json({ error: 'book not found' });
    }
    res.status(200).json(book);
  });

  // ---- Delete a book -----------------------------------------------------
  app.delete('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params['id']);
    if (!id.ok) {
      return res.status(400).json({ error: id.error });
    }
    const deleted = store.delete(id.value);
    if (!deleted) {
      return res.status(404).json({ error: 'book not found' });
    }
    res.status(200).json(deleted);
  });

  // ---- 404 for unknown routes (JSON, not HTML) ------------------------------
  app.use((_req: Request, res: Response) => {
    res.status(404).json({ error: 'not found' });
  });

  // ---- Final error handler: always JSON ------------------------------------
  // Errors raised by body-parser (malformed JSON, etc.) carry an explicit
  // 4xx status and a client-safe message; anything else is an unexpected
  // server-side failure, so we hide the details behind a generic message.
  app.use((err: unknown, _req: Request, res: Response, _next: NextFunction) => {
    if (typeof err === 'object' && err !== null) {
      const e = err as { status?: unknown; statusCode?: unknown; message?: unknown };
      const status = typeof e.status === 'number' ? e.status : typeof e.statusCode === 'number' ? e.statusCode : 0;
      if (status >= 400 && status < 500) {
        const message = typeof e.message === 'string' && e.message !== '' ? e.message : 'bad request';
        res.status(status).json({ error: message });
        return;
      }
    }
    res.status(500).json({ error: 'internal server error' });
  });

  return app;
}

/**
 * Parse a route parameter as a positive integer id.
 *
 * Express types param values as `string | string[]` (a param can be repeated on
 * wildcard/regex routes), so we normalize to a single string first.
 */
function parseId(raw: string | string[] | undefined): { ok: true; value: number } | { ok: false; error: string } {
  const value = Array.isArray(raw) ? raw[0] : raw;
  if (value === undefined || !/^\d+$/.test(value)) {
    return { ok: false, error: 'id must be a positive integer' };
  }
  const num = Number(value);
  if (!Number.isSafeInteger(num) || num < 1) {
    return { ok: false, error: 'id must be a positive integer' };
  }
  return { ok: true, value: num };
}