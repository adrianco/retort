import express, { type ErrorRequestHandler, type Express, type Request } from 'express';
import type { BookRepository } from './repository.ts';
import { parseId, validateBook, type BookInput, type FieldError } from './validation.ts';

/** An error with an HTTP status whose message is safe to show to the client. */
class HttpError extends Error {
  readonly status: number;
  readonly details: FieldError[] | undefined;

  constructor(status: number, message: string, details?: FieldError[]) {
    super(message);
    this.status = status;
    this.details = details;
  }
}

function bookId(req: Request<{ id: string }>): number {
  const id = parseId(req.params.id);
  if (id === undefined) throw new HttpError(400, 'Book ID must be a positive integer');
  return id;
}

function bookBody(req: Request<object>): BookInput {
  // req.is() is false when there is a body of another type, null when there is no body.
  if (req.is('application/json') === false) {
    throw new HttpError(415, 'Content-Type must be application/json');
  }
  const result = validateBook(req.body);
  if (!result.ok) throw new HttpError(400, 'Validation failed', result.errors);
  return result.value;
}

function found<T>(book: T | undefined): T {
  if (book === undefined) throw new HttpError(404, 'Book not found');
  return book;
}

export function createApp(books: BookRepository): Express {
  const app = express();
  app.disable('x-powered-by');
  app.use(express.json());

  app.get('/health', (_req, res) => {
    try {
      books.ping();
      res.json({ status: 'ok' });
    } catch (err) {
      console.error('Health check failed:', err);
      res.status(503).json({ status: 'unavailable' });
    }
  });

  app.post('/books', (req, res) => {
    const book = books.create(bookBody(req));
    res.status(201).location(`/books/${book.id}`).json(book);
  });

  app.get('/books', (req, res) => {
    const { author } = req.query;
    if (author !== undefined && typeof author !== 'string') {
      throw new HttpError(400, 'The author filter may only be given once');
    }
    res.json(books.list(author?.trim()));
  });

  app.get('/books/:id', (req, res) => {
    res.json(found(books.get(bookId(req))));
  });

  app.put('/books/:id', (req, res) => {
    res.json(found(books.update(bookId(req), bookBody(req))));
  });

  app.delete('/books/:id', (req, res) => {
    if (!books.delete(bookId(req))) throw new HttpError(404, 'Book not found');
    res.status(204).end();
  });

  app.use((req) => {
    throw new HttpError(404, `No route for ${req.method} ${req.path}`);
  });

  app.use(errorHandler);
  return app;
}

/** Renders every error as JSON. */
const errorHandler: ErrorRequestHandler = (err, _req, res, next) => {
  if (res.headersSent) return next(err);

  // Express and its body parser also set `status` on the client errors they raise.
  const status: unknown = err?.status;
  if (typeof status !== 'number' || status < 400 || status > 499) {
    console.error('Unhandled error:', err);
    res.status(500).json({ error: 'Internal server error' });
    return;
  }

  const message =
    err.type === 'entity.parse.failed' ? 'Request body is not a valid JSON object' : err.message;
  res.status(status).json({ error: message, details: err.details });
};
