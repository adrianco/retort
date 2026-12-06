/**
 * SQLite-backed storage for the book collection.
 *
 * Uses the built-in `node:sqlite` module (Node >= 22.5) so the service has no
 * native addon to compile or download. All SQL runs through prepared,
 * parameterized statements; user input is never interpolated into SQL text.
 */
import { DatabaseSync } from 'node:sqlite';
import type { Book, CreateBookInput, UpdateBookInput } from './types';

const SCHEMA = `
  CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
  );
`;

/** Normalize a row returned by SQLite into a {@link Book}. */
function rowToBook(row: Record<string, unknown>): Book {
  return {
    id: Number(row['id']),
    title: String(row['title']),
    author: String(row['author']),
    year: row['year'] === null || row['year'] === undefined ? null : Number(row['year']),
    isbn: row['isbn'] === null || row['isbn'] === undefined ? null : String(row['isbn']),
  };
}

export class BookStore {
  private db: DatabaseSync;

  constructor(dbPath: string) {
    this.db = new DatabaseSync(dbPath);
    this.db.exec('PRAGMA foreign_keys = ON;');
    this.db.exec(SCHEMA);
  }

  /** Insert a new book and return it (including its generated id). */
  create(input: CreateBookInput): Book {
    const stmt = this.db.prepare(
      'INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?);',
    );
    const result = stmt.run(input.title, input.author, input.year ?? null, input.isbn ?? null);
    const id = Number(result.lastInsertRowid);
    return this.get(id)!;
  }

  /** Fetch a single book by primary key, or `null` when it does not exist. */
  get(id: number): Book | null {
    const stmt = this.db.prepare('SELECT * FROM books WHERE id = ?;');
    const row = stmt.get(id);
    return row ? rowToBook(row as Record<string, unknown>) : null;
  }

  /**
   * List books, optionally filtered by an exact (case-insensitive) author match.
   * An empty/ommitted filter returns the full list, ordered by id.
   */
  list(author?: string): Book[] {
    if (author !== undefined && author !== null && String(author).trim() !== '') {
      const stmt = this.db.prepare(
        'SELECT * FROM books WHERE lower(author) = lower(?) ORDER BY id;',
      );
      const rows = stmt.all(author) as Array<Record<string, unknown>>;
      return rows.map(rowToBook);
    }
    const stmt = this.db.prepare('SELECT * FROM books ORDER BY id;');
    const rows = stmt.all() as Array<Record<string, unknown>>;
    return rows.map(rowToBook);
  }

  /**
   * Apply a partial update. Only keys present in `updates` are written; an
   * explicit `null` for year/isbn clears the column. Returns the updated book,
   * or `null` when the id does not exist.
   */
  update(id: number, updates: UpdateBookInput): Book | null {
    const fields: string[] = [];
    const values: Array<string | number | null> = [];

    if (updates.title !== undefined) {
      fields.push('title = ?');
      values.push(updates.title);
    }
    if (updates.author !== undefined) {
      fields.push('author = ?');
      values.push(updates.author);
    }
    if (updates.year !== undefined) {
      fields.push('year = ?');
      values.push(updates.year);
    }
    if (updates.isbn !== undefined) {
      fields.push('isbn = ?');
      values.push(updates.isbn);
    }

    if (fields.length === 0) {
      // Nothing to change; behave like a read.
      return this.get(id);
    }

    values.push(id);
    const stmt = this.db.prepare(
      `UPDATE books SET ${fields.join(', ')} WHERE id = ?;`,
    );
    const result = stmt.run(...values);
    if (result.changes === 0) {
      return null; // id did not match any row
    }
    return this.get(id);
  }

  /**
   * Delete a book by id. Returns the deleted book, or `null` when it did not
   * exist.
   */
  delete(id: number): Book | null {
    const existing = this.get(id);
    if (!existing) {
      return null;
    }
    const stmt = this.db.prepare('DELETE FROM books WHERE id = ?;');
    stmt.run(id);
    return existing;
  }

  /** Remove every row (used by tests that need a clean slate). */
  deleteAll(): void {
    this.db.exec('DELETE FROM books;');
  }

  /** Close the underlying database handle. */
  close(): void {
    this.db.close();
  }
}