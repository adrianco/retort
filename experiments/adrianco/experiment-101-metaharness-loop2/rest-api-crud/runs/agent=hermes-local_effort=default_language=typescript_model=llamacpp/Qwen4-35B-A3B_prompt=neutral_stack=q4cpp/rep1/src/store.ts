import { DatabaseSync } from 'node:sqlite';
import type { Book, BookInput, BookPatch } from './types.js';

/** Thrown when an ISBN that already exists in the collection is inserted or updated. */
export class DuplicateIsbnError extends Error {
  constructor(isbn: string) {
    super(`A book with ISBN "${isbn}" already exists`);
    this.name = 'DuplicateIsbnError';
  }
}

/**
 * Storage interface for the book collection.
 * The HTTP layer depends on this interface, not on SQLite directly,
 * which lets tests run against isolated stores.
 */
export interface BookStore {
  create(input: BookInput): Book;
  /** List books, optionally filtered by an (case-insensitive, substring) author match. */
  list(authorFilter?: string): Book[];
  get(id: number): Book | undefined;
  /** Merge-patch a book. Returns undefined when the id does not exist. */
  update(id: number, patch: BookPatch): Book | undefined;
  /** Delete a book. Returns false when the id does not exist. */
  remove(id: number): boolean;
  close(): void;
}

function toBook(row: Record<string, unknown>): Book {
  return {
    id: Number(row['id']),
    title: String(row['title']),
    author: String(row['author']),
    year: row['year'] === null || row['year'] === undefined ? null : Number(row['year']),
    isbn: row['isbn'] === null || row['isbn'] === undefined ? null : String(row['isbn']),
  };
}

function isUniqueConstraintViolation(err: unknown): boolean {
  return err instanceof Error && /unique constraint failed/i.test(err.message);
}

const SELECT_COLUMNS = 'id, title, author, year, isbn';

/**
 * SQLite-backed book store using Node's built-in `node:sqlite` module
 * (no native compilation required).
 */
export class SqliteBookStore implements BookStore {
  private readonly db: DatabaseSync;

  /** @param path Database file path, or ':memory:' for an ephemeral database. */
  constructor(path: string = ':memory:') {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year INTEGER,
        isbn TEXT UNIQUE
      );
      CREATE INDEX IF NOT EXISTS idx_books_author ON books (author);
    `);
  }

  create(input: BookInput): Book {
    const stmt = this.db.prepare('INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)');
    let result;
    try {
      result = stmt.run(input.title, input.author, input.year ?? null, input.isbn ?? null);
    } catch (err) {
      if (isUniqueConstraintViolation(err)) {
        throw new DuplicateIsbnError(String(input.isbn));
      }
      throw err;
    }
    const book = this.get(Number(result.lastInsertRowid));
    if (!book) {
      throw new Error('Inserted book could not be read back');
    }
    return book;
  }

  list(authorFilter?: string): Book[] {
    if (authorFilter !== undefined && authorFilter.trim() !== '') {
      const rows = this.db
        .prepare(
          `SELECT ${SELECT_COLUMNS} FROM books
           WHERE instr(lower(author), lower(?)) > 0
           ORDER BY id`,
        )
        .all(authorFilter.trim());
      return rows.map(toBook);
    }
    const rows = this.db.prepare(`SELECT ${SELECT_COLUMNS} FROM books ORDER BY id`).all();
    return rows.map(toBook);
  }

  get(id: number): Book | undefined {
    const row = this.db.prepare(`SELECT ${SELECT_COLUMNS} FROM books WHERE id = ?`).get(id);
    return row === undefined ? undefined : toBook(row);
  }

  update(id: number, patch: BookPatch): Book | undefined {
    const existing = this.get(id);
    if (!existing) {
      return undefined;
    }
    const title = patch.title !== undefined ? patch.title : existing.title;
    const author = patch.author !== undefined ? patch.author : existing.author;
    const year = patch.year !== undefined ? patch.year : existing.year;
    const isbn = patch.isbn !== undefined ? patch.isbn : existing.isbn;
    try {
      this.db.prepare('UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?')
        .run(title, author, year, isbn, id);
    } catch (err) {
      if (isUniqueConstraintViolation(err)) {
        throw new DuplicateIsbnError(String(isbn));
      }
      throw err;
    }
    return this.get(id);
  }

  remove(id: number): boolean {
    const result = this.db.prepare('DELETE FROM books WHERE id = ?').run(id);
    return Number(result.changes) > 0;
  }

  close(): void {
    this.db.close();
  }
}
