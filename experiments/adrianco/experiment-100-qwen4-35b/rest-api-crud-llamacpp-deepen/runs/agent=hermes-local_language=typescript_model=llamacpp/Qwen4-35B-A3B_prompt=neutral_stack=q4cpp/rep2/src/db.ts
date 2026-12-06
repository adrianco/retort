import { DatabaseSync } from 'node:sqlite';

/** A book as stored in SQLite and returned by the API. */
export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/** Fields required to insert a new book. */
export interface NewBook {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/** Fields that may be changed on an existing book (undefined = leave unchanged). */
export interface BookUpdate {
  title?: string;
  author?: string;
  year?: number | null;
  isbn?: string | null;
}

interface BookRow {
  id: number | bigint;
  title: string;
  author: string;
  year: number | bigint | null;
  isbn: string | null;
}

function toBook(row: BookRow): Book {
  return {
    id: Number(row.id),
    title: row.title,
    author: row.author,
    year: row.year === null || row.year === undefined ? null : Number(row.year),
    isbn: row.isbn === null || row.isbn === undefined ? null : row.isbn,
  };
}

/**
 * Thin data-access layer over SQLite.
 *
 * Uses Node's built-in `node:sqlite` module (DatabaseSync), so the project
 * has zero native dependencies and no compilation step beyond tsc.
 */
export class BookStore {
  private readonly db: DatabaseSync;

  constructor(dbPath: string = ':memory:') {
    this.db = new DatabaseSync(dbPath);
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
  create(book: NewBook): Book {
    const result = this.db
      .prepare('INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)')
      .run(book.title, book.author, book.year, book.isbn);
    const created = this.get(Number(result.lastInsertRowid));
    if (!created) {
      throw new Error('inserted book could not be read back');
    }
    return created;
  }

  /**
   * List all books ordered by id. When `authorFilter` is a non-empty string,
   * only books whose author contains it (case-insensitive substring match)
   * are returned.
   */
  list(authorFilter?: string): Book[] {
    const filter = authorFilter?.trim() ?? '';
    if (filter.length > 0) {
      const rows = this.db
        .prepare(
          "SELECT * FROM books WHERE lower(author) LIKE '%' || lower(?) || '%' ORDER BY id"
        )
        .all(filter) as unknown as BookRow[];
      return rows.map(toBook);
    }
    const rows = this.db.prepare('SELECT * FROM books ORDER BY id').all() as unknown as BookRow[];
    return rows.map(toBook);
  }

  /** Fetch one book by id, or undefined when it does not exist. */
  get(id: number): Book | undefined {
    const row = this.db.prepare('SELECT * FROM books WHERE id = ?').get(id);
    return row ? toBook(row as unknown as BookRow) : undefined;
  }

  /**
   * Update the provided fields of an existing book and return the result.
   * Returns undefined when the book does not exist. `year`/`isbn` set to
   * null clear the value; fields left undefined are unchanged.
   */
  update(id: number, update: BookUpdate): Book | undefined {
    const existing = this.get(id);
    if (!existing) return undefined;

    const assignments: string[] = [];
    const values: Array<string | number | null> = [];
    if (update.title !== undefined) {
      assignments.push('title = ?');
      values.push(update.title);
    }
    if (update.author !== undefined) {
      assignments.push('author = ?');
      values.push(update.author);
    }
    if (update.year !== undefined) {
      assignments.push('year = ?');
      values.push(update.year);
    }
    if (update.isbn !== undefined) {
      assignments.push('isbn = ?');
      values.push(update.isbn);
    }
    if (assignments.length > 0) {
      values.push(id);
      this.db.prepare(`UPDATE books SET ${assignments.join(', ')} WHERE id = ?`).run(...values);
    }
    return this.get(id);
  }

  /** Delete a book. Returns true if a row was removed, false otherwise. */
  remove(id: number): boolean {
    const result = this.db.prepare('DELETE FROM books WHERE id = ?').run(id);
    return Number(result.changes) > 0;
  }

  /** Total number of books stored. */
  count(): number {
    const row = this.db
      .prepare('SELECT COUNT(*) AS n FROM books')
      .get() as unknown as { n: number | bigint };
    return Number(row.n);
  }

  close(): void {
    this.db.close();
  }
}
