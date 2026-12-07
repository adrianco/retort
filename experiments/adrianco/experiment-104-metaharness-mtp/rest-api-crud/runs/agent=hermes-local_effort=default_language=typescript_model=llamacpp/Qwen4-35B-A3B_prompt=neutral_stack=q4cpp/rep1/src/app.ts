import express, {
  type Express,
  type NextFunction,
  type Request,
  type Response,
} from 'express';
import type { BookStore } from './store';
import { parseIdParam, validateBookInput } from './validation';

/**
 * Build the Express application wired to the given book store.
 *
 * The store is injected (dependency injection) so tests can run against
 * an isolated in-memory database.
 */
export function createApp(store: BookStore): Express {
  const app = express();

  // Permissive CORS so the API can also be exercised from a browser.
  app.use((req, res, next) => {
    res.set('Access-Control-Allow-Origin', '*');
    res.set('Access-Control-Allow-Methods', 'GET, POST, PUT, DELETE, OPTIONS');
    res.set('Access-Control-Allow-Headers', 'Content-Type');
    if (req.method === 'OPTIONS') {
      res.status(204).end();
      return;
    }
    next();
  });

  // Accept JSON bodies regardless of the exact Content-Type so simple
  // clients (e.g. `curl -d ...` without headers) still work.
  app.use(express.json({ type: () => true }));

  // --- Health check -------------------------------------------------------
  app.get('/health', (_req: Request, res: Response) => {
    res.status(200).json({ status: 'ok' });
  });

  // --- Create a book ------------------------------------------------------
  app.post('/books', (req: Request, res: Response) => {
    const parsed = validateBookInput(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: parsed.error });
      return;
    }
    const book = store.create(parsed.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  // --- List books (optional ?author= filter) ------------------------------
  app.get('/books', (req: Request, res: Response) => {
    const rawAuthor = req.query.author;
    if (rawAuthor !== undefined && typeof rawAuthor !== 'string') {
      res.status(400).json({ error: 'author query parameter must be a string' });
      return;
    }
    res.json(store.list(rawAuthor));
  });

  // --- Get one book -------------------------------------------------------
  app.get('/books/:id', (req: Request, res: Response) => {
    const id = parseIdParam(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    const book = store.get(id);
    if (!book) {
      res.status(404).json({ error: `book ${id} not found` });
      return;
    }
    res.json(book);
  });

  // --- Update a book (full replacement) -----------------------------------
  app.put('/books/:id', (req: Request, res: Response) => {
    const id = parseIdParam(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    const parsed = validateBookInput(req.body);
    if (!parsed.ok) {
      res.status(400).json({ error: parsed.error });
      return;
    }
    const book = store.update(id, parsed.value);
    if (!book) {
      res.status(404).json({ error: `book ${id} not found` });
      return;
    }
    res.json(book);
  });

  // --- Delete a book ------------------------------------------------------
  app.delete('/books/:id', (req: Request, res: Response) => {
    const id = parseIdParam(req.params.id);
    if (id === null) {
      res.status(400).json({ error: 'book id must be a positive integer' });
      return;
    }
    if (!store.delete(id)) {
      res.status(404).json({ error: `book ${id} not found` });
      return;
    }
    res.status(204).end();
  });

  // --- Unknown routes: JSON 404 -------------------------------------------
  app.use((req: Request, res: Response) => {
    res.status(404).json({ error: `cannot ${req.method} ${req.path}` });
  });

  // --- Error handler: malformed JSON, unexpected failures ------------------
  app.use((err: unknown, _req: Request, res: Response, _next: NextFunction) => {
    const httpErr = err as { status?: number; type?: string; message?: string };
    if (
      httpErr &&
      typeof httpErr.status === 'number' &&
      httpErr.status >= 400 &&
      httpErr.status < 500
    ) {
      const message =
        httpErr.type === 'entity.parse.failed'
          ? 'request body is not valid JSON'
          : httpErr.message || 'bad request';
      res.status(httpErr.status).json({ error: message });
      return;
    }
    console.error('unhandled error:', err);
    res.status(500).json({ error: 'internal server error' });
  });

  return app;
}
