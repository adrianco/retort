import { Router, Request, Response } from 'express';
import {
  createBook,
  getAllBooks,
  getBookById,
  updateBook,
  deleteBook
} from '../repository';

const router = Router();

function parseId(idParam: string): number | null {
  const id = parseInt(idParam, 10);
  return isNaN(id) ? null : id;
}

// POST /books — Create a new book
router.post('/books', (req: Request, res: Response) => {
  const { title, author, year, isbn } = req.body;

  // Validation: title and author are required
  if (!title || typeof title !== 'string' || title.trim().length === 0) {
    return res.status(400).json({ error: 'title is required and must be a non-empty string' });
  }

  if (!author || typeof author !== 'string' || author.trim().length === 0) {
    return res.status(400).json({ error: 'author is required and must be a non-empty string' });
  }

  if (year !== undefined && year !== null) {
    const parsedYear = parseInt(year, 10);
    if (isNaN(parsedYear) || parsedYear < 0 || parsedYear > 3000) {
      return res.status(400).json({ error: 'year must be a valid number' });
    }
  }

  try {
    const book = createBook({
      title: title.trim(),
      author: author.trim(),
      year: year !== undefined && year !== null ? parseInt(year, 10) : null,
      isbn: isbn || null
    });

    return res.status(201).json(book);
  } catch (error) {
    return res.status(500).json({ error: 'Failed to create book' });
  }
});

// GET /books — List all books (support ?author= filter)
router.get('/books', (req: Request, res: Response) => {
  const authorFilter = req.query.author as string | undefined;

  try {
    const books = getAllBooks(authorFilter);
    return res.status(200).json(books);
  } catch (error) {
    return res.status(500).json({ error: 'Failed to list books' });
  }
});

// GET /books/:id — Get a single book by ID
router.get('/books/:id', (req: Request, res: Response) => {
  const id = parseId(req.params.id);

  if (id === null) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  try {
    const book = getBookById(id);

    if (!book) {
      return res.status(404).json({ error: 'Book not found' });
    }

    return res.status(200).json(book);
  } catch (error) {
    return res.status(500).json({ error: 'Failed to get book' });
  }
});

// PUT /books/:id — Update a book
router.put('/books/:id', (req: Request, res: Response) => {
  const id = parseId(req.params.id);

  if (id === null) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  const { title, author, year, isbn } = req.body;

  // Validation: if title or author provided, they must be non-empty strings
  if (title !== undefined && (typeof title !== 'string' || title.trim().length === 0)) {
    return res.status(400).json({ error: 'title must be a non-empty string' });
  }

  if (author !== undefined && (typeof author !== 'string' || author.trim().length === 0)) {
    return res.status(400).json({ error: 'author must be a non-empty string' });
  }

  if (year !== undefined && year !== null) {
    const parsedYear = parseInt(year, 10);
    if (isNaN(parsedYear) || parsedYear < 0 || parsedYear > 3000) {
      return res.status(400).json({ error: 'year must be a valid number' });
    }
  }

  try {
    const updateData: any = {};

    if (title !== undefined) updateData.title = title.trim();
    if (author !== undefined) updateData.author = author.trim();
    if (year !== undefined) updateData.year = year !== null ? parseInt(year, 10) : null;
    if (isbn !== undefined) updateData.isbn = isbn || null;

    const book = updateBook(id, updateData);

    if (!book) {
      return res.status(404).json({ error: 'Book not found' });
    }

    return res.status(200).json(book);
  } catch (error) {
    return res.status(500).json({ error: 'Failed to update book' });
  }
});

// DELETE /books/:id — Delete a book
router.delete('/books/:id', (req: Request, res: Response) => {
  const id = parseId(req.params.id);

  if (id === null) {
    return res.status(400).json({ error: 'Invalid book ID' });
  }

  try {
    const deleted = deleteBook(id);

    if (!deleted) {
      return res.status(404).json({ error: 'Book not found' });
    }

    return res.status(204).send();
  } catch (error) {
    return res.status(500).json({ error: 'Failed to delete book' });
  }
});

export default router;