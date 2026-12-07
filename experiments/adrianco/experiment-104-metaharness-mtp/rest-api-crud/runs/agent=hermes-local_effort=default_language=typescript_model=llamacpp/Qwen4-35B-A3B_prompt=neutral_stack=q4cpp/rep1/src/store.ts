import { DatabaseSync } from 'node:sqlite';
import type { Book, BookInput } from './types';

interface BookRow {
  id: number | bigint;
  title: string;
  author: string;
  year: number | bigint | null;
  isbn: string | null;
}

const COLUMNS = 'id, title, author, year, isbn';

/**
 * Escape LIKE wildcard characters so user-supplied filter values are
 * matched literally (the query uses `ESCAPE '\'`).
 */
function escapeLikePattern(value: string): string {
  return value.replace(/[%_\\]/g, (match) => '\\' + match);
}

function toBook(row: BookRow): Book {
  return {
    id: Number(row.id),
    title: String(row.title),
    author: String(row.author),
    year: row.year === null || row.year === undefined ? null : Number(row.year),
    isbn: row.isbn === null || row.isbn === undefined ? null : String(row.isbn),
  };
}

/**
 * SQLite-backed store for the book collection.
 *
 * Uses Node's built-in `node:sqlite` (synchronous, zero native
 * dependencies). Pass ':memory:' for an ephemeral database (used by the
 * test suite) or a file path for persistent storage.
 */
export class BookStore {
  private readonly db: DatabaseSync;

  constructor(dbPath: string = ':memory:') {
    this.db = new DatabaseSync(dbPath);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT NOT NULL,
        author TEXT NOT NULL,
        year   INTEGER,
        isbn   TEXT
      )
    `);
  }

  /** Insert a new book and return the stored record (with generated id). */
  create(input: BookInput): Book {
    const result = this.db
      .prepare('INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)')
      .run(input.title, input.author, input.year ?? null, input.isbn ?? null);
    const book = this.get(Number(result.lastInsertRowid));
    if (!book) {
      throw new Error('failed to read back inserted book');
    }
    return book;
  }

  /**
   * List all books ordered by id. When `author` is provided, keep only
   * books whose author contains it (case-insensitive substring match).
   */
  list(author?: string): Book[] {
    if (author === undefined) {
      const rows = this.db.prepare(`SELECT ${COLUMNS} FROM books ORDER BY id`).all();
      return (rows as unknown as BookRow[]).map(toBook);
    }
    const pattern = `%${escapeLikePattern(author)}%`;
    const rows = this.db
      .prepare(
        `SELECT ${COLUMNS} FROM books WHERE lower(author) LIKE lower(?) ESCAPE '\\' ORDER BY id`,
      )
      .all(pattern);
    return (rows as unknown as BookRow[]).map(toBook);
  }

  /** Fetch a single book by id, or undefined when it does not exist. */
  get(id: number): Book | undefined {
    const row = this.db
      .prepare(`SELECT ${COLUMNS} FROM books WHERE id = ?`)
      .get(id) as unknown as BookRow | undefined;
    return row ? toBook(row) : undefined;
  }

  /**
   * Replace the stored record for `id` with `input`. Returns the updated
   * book, or undefined when no book with that id exists.
   */
  update(id: number, input: BookInput): Book | undefined {
    const existing = this.get(id);
    if (!existing) {
      return undefined;
    }
    this.db
      .prepare('UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?')
      .run(input.title, input.author, input.year ?? null, input.isbn ?? null, id);
    return this.get(id);
  }

  /** Delete the book with `id`. Returns true when a row was removed. */
  delete(id: number): boolean {
    const result = this.db.prepare('DELETE FROM books WHERE id = ?').run(id);
    return Number(result.changes) > 0;
  }

  /** Remove every book (used to reset state between tests). */
  clear(): void {
    this.db.exec('DELETE FROM books');
  }

  /** Number of stored books. */
  count(): number {
    const row = this.db.prepare('SELECT COUNT(*) AS n FROM books').get() as
      | { n: number | bigint }
      | undefined;
    return row ? Number(row.n) : 0;
  }

  close(): void {
    this.db.close();
  }
}
