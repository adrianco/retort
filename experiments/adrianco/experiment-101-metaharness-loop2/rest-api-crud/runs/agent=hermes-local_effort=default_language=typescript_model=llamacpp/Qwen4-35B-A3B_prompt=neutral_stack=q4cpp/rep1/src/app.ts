import express from 'express';
import type { Express, NextFunction, Request, Response } from 'express';
import { DuplicateIsbnError, type BookStore } from './store.js';
import { parseCreateBook, parseUpdateBook } from './validation.js';

/** Parse a path-parameter id; returns null when it is not a positive integer. */
function parseId(raw: string): number | null {
  if (!/^\d+$/.test(raw)) return null;
  const id = Number(raw);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

function sendInvalidId(res: Response): void {
  res.status(400).json({
    error: 'validation_failed',
    details: ['id must be a positive integer'],
  });
}

function sendNotFound(res: Response, id: number | string): void {
  res.status(404).json({ error: 'not_found', message: `Book ${id} not found` });
}

/**
 * Build the Express application around a book store.
 * The store is injected so tests can run against isolated databases.
 */
export function createApp(store: BookStore): Express {
  const app = express();
  app.use(express.json());

  app.get('/health', (_req, res) => {
    res.status(200).json({ status: 'ok', uptimeSeconds: Math.round(process.uptime()) });
  });

  app.get('/books', (req, res) => {
    const rawAuthor = req.query['author'];
    const author =
      typeof rawAuthor === 'string' && rawAuthor.trim() !== '' ? rawAuthor.trim() : undefined;
    res.status(200).json(store.list(author));
  });

  app.post('/books', (req, res) => {
    const parsed = parseCreateBook(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: 'validation_failed', details: parsed.errors });
      return;
    }
    try {
      const book = store.create(parsed.value);
      res.status(201).location(`/books/${book.id}`).json(book);
    } catch (err) {
      if (err instanceof DuplicateIsbnError) {
        res.status(409).json({ error: 'duplicate_isbn', message: err.message });
        return;
      }
      throw err;
    }
  });

  app.get('/books/:id', (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) {
      sendInvalidId(res);
      return;
    }
    const book = store.get(id);
    if (!book) {
      sendNotFound(res, id);
      return;
    }
    res.status(200).json(book);
  });

  app.put('/books/:id', (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) {
      sendInvalidId(res);
      return;
    }
    const parsed = parseUpdateBook(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: 'validation_failed', details: parsed.errors });
      return;
    }
    try {
      const book = store.update(id, parsed.value);
      if (!book) {
        sendNotFound(res, id);
        return;
      }
      res.status(200).json(book);
    } catch (err) {
      if (err instanceof DuplicateIsbnError) {
        res.status(409).json({ error: 'duplicate_isbn', message: err.message });
        return;
      }
      throw err;
    }
  });

  app.delete('/books/:id', (req, res) => {
    const id = parseId(req.params.id);
    if (id === null) {
      sendInvalidId(res);
      return;
    }
    if (!store.remove(id)) {
      sendNotFound(res, id);
      return;
    }
    res.status(204).end();
  });

  // Unknown routes -> JSON 404 (instead of Express's HTML default).
  app.use((req, res) => {
    res.status(404).json({ error: 'not_found', message: `Cannot ${req.method} ${req.path}` });
  });

  // Central error handler -> always JSON. Catches malformed request bodies
  // from express.json() (status 400, type 'entity.parse.failed') and anything thrown.
  app.use((err: unknown, _req: Request, res: Response, _next: NextFunction) => {
    const e = err as { status?: number; statusCode?: number; type?: string; message?: string };
    const status =
      typeof e.status === 'number' ? e.status : typeof e.statusCode === 'number' ? e.statusCode : 500;
    if (status >= 500) {
      console.error('Unhandled error:', err);
      res.status(500).json({ error: 'internal_error', message: 'An unexpected error occurred' });
      return;
    }
    if (e.type === 'entity.parse.failed' || status === 400) {
      res.status(400).json({ error: 'invalid_json', message: 'Request body is not valid JSON' });
      return;
    }
    res.status(status).json({ error: 'bad_request', message: e.message ?? 'Bad request' });
  });

  return app;
}
