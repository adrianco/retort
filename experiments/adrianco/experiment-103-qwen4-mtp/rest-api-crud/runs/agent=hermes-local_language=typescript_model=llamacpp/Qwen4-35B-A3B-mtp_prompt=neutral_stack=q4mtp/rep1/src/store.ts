import { DatabaseSync } from 'node:sqlite';

/**
 * A book as stored and returned by the API.
 */
export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/**
 * Full book representation used for create and update operations.
 * `year` and `isbn` are optional at the input level but normalized to
 * `number | null` / `string | null` before persistence.
 */
export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/**
 * SQLite-backed persistence layer for the book collection.
 *
 * Uses Node's built-in `node:sqlite` (DatabaseSync), so the service has
 * zero native dependencies. All methods are synchronous.
 */
export class BookStore {
  private readonly db: DatabaseSync;

  /**
   * @param path Database file path, or ':memory:' for an in-memory database.
   */
  constructor(path: string = ':memory:') {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year INTEGER,
        isbn TEXT
      )
    `);
  }

  /** Insert a new book and return it (with generated id). */
  create(input: BookInput): Book {
    const result = this.db
      .prepare('INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)')
      .run(input.title, input.author, input.year, input.isbn);
    const book = this.get(Number(result.lastInsertRowid));
    if (!book) {
      throw new Error('Insert succeeded but the book could not be read back');
    }
    return book;
  }

  /**
   * List books ordered by id. When `authorFilter` is a non-empty string,
   * only books whose author contains it (case-insensitive substring match)
   * are returned. LIKE wildcards in the filter value are escaped.
   */
  list(authorFilter?: string): Book[] {
    const columns = 'id, title, author, year, isbn';
    if (authorFilter !== undefined && authorFilter !== '') {
      const escaped = authorFilter.replace(/[\\%_]/g, (ch) => `\\${ch}`);
      const rows = this.db
        .prepare(
          `SELECT ${columns} FROM books
           WHERE lower(author) LIKE '%' || lower(?) || '%' ESCAPE '\\'
           ORDER BY id`
        )
        .all(escaped);
      return rows.map((row: unknown) => this.mapRow(row));
    }
    const rows = this.db.prepare(`SELECT ${columns} FROM books ORDER BY id`).all();
    return rows.map((row: unknown) => this.mapRow(row));
  }

  /** Fetch a single book by id, or null when it does not exist. */
  get(id: number): Book | null {
    const row = this.db
      .prepare('SELECT id, title, author, year, isbn FROM books WHERE id = ?')
      .get(id);
    return row === undefined || row === null ? null : this.mapRow(row);
  }

  /**
   * Replace the stored representation of a book. Returns the updated book,
   * or null when no book with that id exists.
   */
  update(id: number, input: BookInput): Book | null {
    const result = this.db
      .prepare('UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?')
      .run(input.title, input.author, input.year, input.isbn, id);
    if (Number(result.changes) === 0) {
      return null;
    }
    return this.get(id);
  }

  /** Delete a book. Returns true when a row was removed. */
  delete(id: number): boolean {
    const result = this.db.prepare('DELETE FROM books WHERE id = ?').run(id);
    return Number(result.changes) > 0;
  }

  /** Close the underlying database connection. */
  close(): void {
    this.db.close();
  }

  private mapRow(row: unknown): Book {
    if (typeof row !== 'object' || row === null) {
      throw new Error('Unexpected database row shape');
    }
    const r = row as Record<string, unknown>;
    return {
      id: Number(r['id']),
      title: String(r['title']),
      author: String(r['author']),
      year: r['year'] === null || r['year'] === undefined ? null : Number(r['year']),
      isbn: r['isbn'] === null || r['isbn'] === undefined ? null : String(r['isbn']),
    };
  }
}