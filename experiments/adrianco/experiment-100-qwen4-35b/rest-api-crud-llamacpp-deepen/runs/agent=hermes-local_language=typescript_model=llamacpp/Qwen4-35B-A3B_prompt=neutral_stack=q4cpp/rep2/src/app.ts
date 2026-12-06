import express, { Express, NextFunction, Request, Response } from 'express';
import { Book, BookStore } from './db';
import { parseCreateBody, parseUpdateBody } from './validation';

/** Parse a route `:id` parameter; returns null when it is not a positive integer. */
function parseId(raw: unknown): number | null {
  if (typeof raw !== 'string' || !/^\d+$/.test(raw)) return null;
  const id = Number(raw);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/** Extract the optional ?author= query filter (first value wins if repeated). */
function authorFilterFrom(query: Request['query']): string | undefined {
  const raw = query.author;
  if (typeof raw === 'string') return raw;
  if (Array.isArray(raw) && typeof raw[0] === 'string') return raw[0];
  return undefined;
}

/**
 * Build the Express application around an injected BookStore, so tests can
 * run against a temporary database.
 */
export function createApp(store: BookStore): Express {
  const app = express();
  app.use(express.json());

  // Health check.
  app.get('/health', (_req: Request, res: Response) => {
    res.status(200).json({ status: 'ok' });
  });

  // Create a book.
  app.post('/books', (req: Request, res: Response) => {
    const parsed = parseCreateBody(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: parsed.errors.join('; ') });
      return;
    }
    const book: Book = store.create(parsed.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  // List books, optionally filtered by ?author=.
  app.get('/books', (req: Request, res: Response) => {
    res.status(200).json(store.list(authorFilterFrom(req.query)));
  });

  // Fetch one book.
  app.get('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    const book = store.get(id);
    if (!book) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    res.status(200).json(book);
  });

  // Update a book (partial updates allowed).
  app.put('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    const parsed = parseUpdateBody(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: parsed.errors.join('; ') });
      return;
    }
    const book = store.update(id, parsed.value);
    if (!book) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    res.status(200).json(book);
  });

  // Delete a book.
  app.delete('/books/:id', (req: Request, res: Response) => {
    const id = parseId(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    if (!store.remove(id)) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    res.status(204).send();
  });

  // Any unmatched route gets a JSON 404 instead of the HTML default.
  app.use((_req: Request, res: Response) => {
    res.status(404).json({ error: 'not found' });
  });

  // Central error handler: malformed JSON bodies become 400s, everything
  // else is logged and reported as a 500.
  app.use((err: unknown, _req: Request, res: Response, _next: NextFunction) => {
    const e = err as { type?: string; status?: number; message?: string } | undefined;
    if (err instanceof SyntaxError || e?.type === 'entity.parse.failed') {
      res.status(400).json({ error: 'invalid JSON in request body' });
      return;
    }
    if (e && typeof e.status === 'number' && e.status >= 400 && e.status < 500) {
      res.status(e.status).json({ error: e.message || 'bad request' });
      return;
    }
    console.error(err);
    res.status(500).json({ error: 'internal server error' });
  });

  return app;
}
