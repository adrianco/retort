import express, { Request, Response, NextFunction } from 'express';
import * as store from './db';

interface ValidationError {
  field: string;
  message: string;
}

function validateBook(body: any, requireAll: boolean): { errors: ValidationError[]; clean: any } {
  const errors: ValidationError[] = [];
  const clean: any = {};

  const hasTitle = body.title !== undefined && body.title !== null && String(body.title).trim() !== '';
  const hasAuthor = body.author !== undefined && body.author !== null && String(body.author).trim() !== '';

  if (requireAll) {
    if (!hasTitle) errors.push({ field: 'title', message: 'title is required' });
    if (!hasAuthor) errors.push({ field: 'author', message: 'author is required' });
  } else {
    if (body.title !== undefined && !hasTitle) {
      errors.push({ field: 'title', message: 'title must be a non-empty string' });
    }
    if (body.author !== undefined && !hasAuthor) {
      errors.push({ field: 'author', message: 'author must be a non-empty string' });
    }
  }

  if (hasTitle) clean.title = String(body.title).trim();
  if (hasAuthor) clean.author = String(body.author).trim();

  if (body.year !== undefined) {
    if (body.year === null) {
      clean.year = null; // explicit null clears the optional field
    } else {
      const year = Number(body.year);
      if (!Number.isInteger(year) || year < 0 || year > 9999) {
        errors.push({ field: 'year', message: 'year must be an integer' });
      } else {
        clean.year = year;
      }
    }
  } else if (requireAll) {
    clean.year = null;
  }

  if (body.isbn !== undefined) {
    if (body.isbn === null) {
      clean.isbn = null; // explicit null clears the optional field
    } else {
      const isbn = String(body.isbn).trim();
      if (isbn === '') {
        errors.push({ field: 'isbn', message: 'isbn must be a non-empty string when provided' });
      } else {
        clean.isbn = isbn;
      }
    }
  } else if (requireAll) {
    clean.isbn = null;
  }

  // Reject unknown fields to catch typos in payloads.
  const allowed = new Set(['title', 'author', 'year', 'isbn']);
  for (const key of Object.keys(body ?? {})) {
    if (!allowed.has(key)) {
      errors.push({ field: key, message: `unknown field '${key}'` });
    }
  }

  return { errors, clean };
}

export function createApp(): express.Express {
  const app = express();
  app.use(express.json());

  app.get('/health', (_req: Request, res: Response) => {
    res.status(200).json({ status: 'ok' });
  });

  app.get('/books', (req: Request, res: Response) => {
    const author = typeof req.query.author === 'string' ? req.query.author : undefined;
    const books = store.listBooks(author);
    res.status(200).json(books);
  });

  app.get('/books/:id', (req: Request, res: Response) => {
    const id = Number(req.params.id);
    if (!Number.isInteger(id) || id <= 0) {
      res.status(400).json({ error: 'id must be a positive integer' });
      return;
    }
    const book = store.getBook(id);
    if (!book) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    res.status(200).json(book);
  });

  app.post('/books', (req: Request, res: Response) => {
    const { errors, clean } = validateBook(req.body ?? {}, true);
    if (errors.length > 0) {
      res.status(400).json({ errors });
      return;
    }
    const book = store.insertBook(clean.title, clean.author, clean.year ?? null, clean.isbn ?? null);
    res.status(201).json(book);
  });

  app.put('/books/:id', (req: Request, res: Response) => {
    const id = Number(req.params.id);
    if (!Number.isInteger(id) || id <= 0) {
      res.status(400).json({ error: 'id must be a positive integer' });
      return;
    }
    const existing = store.getBook(id);
    if (!existing) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    const { errors, clean } = validateBook(req.body ?? {}, false);
    if (errors.length > 0) {
      res.status(400).json({ errors });
      return;
    }
    const updated = store.updateBook(id, clean);
    res.status(200).json(updated);
  });

  app.delete('/books/:id', (req: Request, res: Response) => {
    const id = Number(req.params.id);
    if (!Number.isInteger(id) || id <= 0) {
      res.status(400).json({ error: 'id must be a positive integer' });
      return;
    }
    const deleted = store.deleteBook(id);
    if (!deleted) {
      res.status(404).json({ error: 'book not found' });
      return;
    }
    res.status(204).end();
  });

  // JSON parse errors (malformed bodies) → 400
  app.use((err: any, _req: Request, res: Response, _next: NextFunction) => {
    if (err && err.type === 'entity.parse.failed') {
      res.status(400).json({ error: 'invalid JSON body' });
      return;
    }
    res.status(500).json({ error: 'internal server error' });
  });

  return app;
}
