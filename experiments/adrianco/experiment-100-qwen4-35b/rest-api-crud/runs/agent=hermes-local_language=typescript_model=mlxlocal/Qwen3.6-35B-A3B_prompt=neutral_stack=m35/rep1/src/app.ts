import express, { Request, Response, NextFunction } from 'express';
import db from './db';

const app = express();
app.use(express.json());

// --- Types ---

interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

interface CreateBookInput {
  title: string;
  author: string;
  year?: number;
  isbn?: string;
}

// --- Health check ---

app.get('/health', (_req: Request, res: Response) => {
  res.status(200).json({ status: 'ok' });
});

// --- POST /books — Create a new book ---

app.post('/books', (req: Request, res: Response) => {
  const { title, author, year, isbn } = req.body;

  // Validation: title and author are required
  if (!title || typeof title !== 'string' || title.trim() === '') {
    return res.status(400).json({ error: 'title is required' });
  }
  if (!author || typeof author !== 'string' || author.trim() === '') {
    return res.status(400).json({ error: 'author is required' });
  }

  const stmt = db.prepare(`
    INSERT INTO books (title, author, year, isbn)
    VALUES (@title, @author, @year, @isbn)
  `);

  try {
    const info = stmt.run({
      title: title.trim(),
      author: author.trim(),
      year: year ?? null,
      isbn: isbn ?? null,
    });

    const book = db.prepare('SELECT * FROM books WHERE id = ?').get(info.lastInsertRowid) as Book;
    res.status(201).json(book);
  } catch (err: unknown) {
    if (err instanceof Error && err.message.includes('UNIQUE constraint failed')) {
      return res.status(409).json({ error: 'A book with this ISBN already exists' });
    }
    throw err;
  }
});

// --- GET /books — List all books (optional ?author= filter) ---

app.get('/books', (req: Request, res: Response) => {
  const authorInput = req.query.author;
  const author = typeof authorInput === 'string' ? authorInput : null;

  let books: Book[];

  if (author && author.trim() !== '') {
    const stmt = db.prepare('SELECT * FROM books WHERE author = ?');
    books = stmt.all(author.trim()) as Book[];
  } else {
    const stmt = db.prepare('SELECT * FROM books');
    books = stmt.all() as Book[];
  }

  res.status(200).json(books);
});

// --- GET /books/:id — Get a single book ---

app.get('/books/:id', (req: Request, res: Response) => {
  const id = parseInt(req.params.id as string, 10);

  if (isNaN(id)) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  const book = db.prepare('SELECT * FROM books WHERE id = ?').get(id) as Book | undefined;

  if (!book) {
    return res.status(404).json({ error: 'Book not found' });
  }

  res.status(200).json(book);
});

// --- PUT /books/:id — Update a book ---

app.put('/books/:id', (req: Request, res: Response) => {
  const id = parseInt(req.params.id as string, 10);

  if (isNaN(id)) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  const existing = db.prepare('SELECT * FROM books WHERE id = ?').get(id) as Book | undefined;

  if (!existing) {
    return res.status(404).json({ error: 'Book not found' });
  }

  const { title, author, year, isbn } = req.body;

  // Validation: title and author are required if provided
  if (title !== undefined && (typeof title !== 'string' || title.trim() === '')) {
    return res.status(400).json({ error: 'title must be a non-empty string' });
  }
  if (author !== undefined && (typeof author !== 'string' || author.trim() === '')) {
    return res.status(400).json({ error: 'author must be a non-empty string' });
  }

  const newTitle = title !== undefined ? title.trim() : existing.title;
  const newAuthor = author !== undefined ? author.trim() : existing.author;
  const newYear = year !== undefined ? year : existing.year;
  const newIsbn = isbn !== undefined ? isbn : existing.isbn;

  const stmt = db.prepare(`
    UPDATE books
    SET title = @title, author = @author, year = @year, isbn = @isbn
    WHERE id = @id
  `);

  try {
    stmt.run({ id, title: newTitle, author: newAuthor, year: newYear, isbn: newIsbn });
    const updated = db.prepare('SELECT * FROM books WHERE id = ?').get(id) as Book;
    res.status(200).json(updated);
  } catch (err: unknown) {
    if (err instanceof Error && err.message.includes('UNIQUE constraint failed')) {
      return res.status(409).json({ error: 'A book with this ISBN already exists' });
    }
    throw err;
  }
});

// --- DELETE /books/:id — Delete a book ---

app.delete('/books/:id', (req: Request, res: Response) => {
  const id = parseInt(req.params.id as string, 10);

  if (isNaN(id)) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  const existing = db.prepare('SELECT * FROM books WHERE id = ?').get(id) as Book | undefined;

  if (!existing) {
    return res.status(404).json({ error: 'Book not found' });
  }

  db.prepare('DELETE FROM books WHERE id = ?').run(id);
  res.status(200).json({ message: 'Book deleted', book: existing });
});

// --- 404 handler ---

app.use((_req: Request, res: Response) => {
  res.status(404).json({ error: 'Not found' });
});

// --- Error handler ---

app.use((err: Error, _req: Request, res: Response, _next: NextFunction) => {
  console.error(err.stack);
  res.status(500).json({ error: 'Internal server error' });
});

export { app };
