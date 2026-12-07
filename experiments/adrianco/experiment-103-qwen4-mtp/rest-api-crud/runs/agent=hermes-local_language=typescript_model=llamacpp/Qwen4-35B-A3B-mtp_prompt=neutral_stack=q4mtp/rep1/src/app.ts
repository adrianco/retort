import express, {
  type Express,
  type NextFunction,
  type Request,
  type Response,
} from 'express';
import { BookStore, type BookInput } from './store';

/**
 * Result of validating a book payload.
 */
type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; errors: string[] };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Validate a full book representation (used by both POST and PUT).
 *
 * Rules:
 * - title: required, non-empty string
 * - author: required, non-empty string
 * - year: optional; when present must be an integer (null clears it)
 * - isbn: optional; when present must be a non-empty string (null clears it)
 */
function validateBookInput(body: Record<string, unknown>): ValidationResult {
  const errors: string[] = [];

  const titleValid =
    typeof body['title'] === 'string' && (body['title'] as string).trim() !== '';
  if (!titleValid) {
    errors.push('title is required and must be a non-empty string');
  }

  const authorValid =
    typeof body['author'] === 'string' && (body['author'] as string).trim() !== '';
  if (!authorValid) {
    errors.push('author is required and must be a non-empty string');
  }

  let year: number | null = null;
  if (body['year'] !== undefined && body['year'] !== null) {
    if (typeof body['year'] === 'number' && Number.isInteger(body['year'])) {
      year = body['year'];
    } else {
      errors.push('year must be an integer number');
    }
  }

  let isbn: string | null = null;
  if (body['isbn'] !== undefined && body['isbn'] !== null) {
    if (typeof body['isbn'] === 'string' && (body['isbn'] as string).trim() !== '') {
      isbn = (body['isbn'] as string).trim();
    } else {
      errors.push('isbn must be a non-empty string');
    }
  }

  if (errors.length > 0) {
    return { ok: false, errors };
  }

  return {
    ok: true,
    value: {
      title: (body['title'] as string).trim(),
      author: (body['author'] as string).trim(),
      year,
      isbn,
    },
  };
}

/** Parse a path id; returns null when it is not a positive integer. */
function parseBookId(raw: string | string[] | undefined): number | null {
  const value = Array.isArray(raw) ? raw[0] : raw;
  if (value === undefined || !/^\d+$/.test(value)) {
    return null;
  }
  const n = Number(value);
  return Number.isSafeInteger(n) && n > 0 ? n : null;
}

/**
 * Build the Express application around a BookStore instance.
 *
 * The store is injected so tests can run against fresh in-memory databases.
 */
export function createApp(store: BookStore): Express {
  const app = express();
  app.use(express.json());

  // Health check
  app.get('/health', (_req: Request, res: Response) => {
    res.json({ status: 'ok' });
  });

  // List books, optionally filtered by ?author= (case-insensitive substring)
  app.get('/books', (req: Request, res: Response) => {
    const rawAuthor = req.query['author'];
    let authorFilter: string | undefined;
    if (rawAuthor !== undefined) {
      const value = Array.isArray(rawAuthor) ? rawAuthor[0] : rawAuthor;
      if (typeof value !== 'string') {
        return res
          .status(400)
          .json({ error: 'author query parameter must be a string' });
      }
      const trimmed = value.trim();
      if (trimmed !== '') {
        authorFilter = trimmed;
      }
    }
    res.json(store.list(authorFilter));
  });

  // Create a book
  app.post('/books', (req: Request, res: Response) => {
    if (!isRecord(req.body)) {
      return res
        .status(400)
        .json({ errors: ['Request body must be a JSON object'] });
    }
    const result = validateBookInput(req.body);
    if (!result.ok) {
      return res.status(400).json({ errors: result.errors });
    }
    const book = store.create(result.value);
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  // Get a single book
  app.get('/books/:id', (req: Request, res: Response) => {
    const id = parseBookId(req.params['id']);
    if (id === null) {
      return res.status(400).json({ error: 'Book id must be a positive integer' });
    }
    const book = store.get(id);
    if (!book) {
      return res.status(404).json({ error: 'Book not found' });
    }
    res.json(book);
  });

  // Replace a book (full update; title and author required)
  app.put('/books/:id', (req: Request, res: Response) => {
    const id = parseBookId(req.params['id']);
    if (id === null) {
      return res.status(400).json({ error: 'Book id must be a positive integer' });
    }
    if (!isRecord(req.body)) {
      return res
        .status(400)
        .json({ errors: ['Request body must be a JSON object'] });
    }
    const result = validateBookInput(req.body);
    if (!result.ok) {
      return res.status(400).json({ errors: result.errors });
    }
    const book = store.update(id, result.value);
    if (!book) {
      return res.status(404).json({ error: 'Book not found' });
    }
    res.json(book);
  });

  // Delete a book
  app.delete('/books/:id', (req: Request, res: Response) => {
    const id = parseBookId(req.params['id']);
    if (id === null) {
      return res.status(400).json({ error: 'Book id must be a positive integer' });
    }
    const deleted = store.delete(id);
    if (!deleted) {
      return res.status(404).json({ error: 'Book not found' });
    }
    res.status(204).end();
  });

  // JSON 404 for any unmatched route
  app.use((req: Request, res: Response) => {
    res.status(404).json({ error: `Cannot ${req.method} ${req.path}` });
  });

  // Central error handler: always JSON, maps body-parser errors to 4xx
  app.use((err: unknown, _req: Request, res: Response, next: NextFunction) => {
    if (res.headersSent) {
      next(err);
      return;
    }
    const e = err as { status?: number; type?: string; message?: string };
    const status = typeof e.status === 'number' ? e.status : 500;
    if (status >= 400 && status < 500) {
      const message =
        e.type === 'entity.parse.failed'
          ? 'Invalid JSON in request body'
          : e.message || 'Bad request';
      res.status(status).json({ error: message });
      return;
    }
    console.error(err);
    res.status(500).json({ error: 'Internal server error' });
  });

  return app;
}