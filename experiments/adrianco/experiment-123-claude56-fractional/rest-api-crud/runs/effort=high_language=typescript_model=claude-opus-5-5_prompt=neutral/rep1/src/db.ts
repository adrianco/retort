import { DatabaseSync } from "node:sqlite";
import type { Book, BookInput } from "./types.js";

interface BookRow {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
  created_at: string;
  updated_at: string;
}

function toBook(row: BookRow): Book {
  return {
    id: Number(row.id),
    title: row.title,
    author: row.author,
    year: row.year === null ? null : Number(row.year),
    isbn: row.isbn,
    createdAt: row.created_at,
    updatedAt: row.updated_at,
  };
}

export class DuplicateIsbnError extends Error {
  constructor(isbn: string) {
    super(`A book with isbn ${isbn} already exists`);
    this.name = "DuplicateIsbnError";
  }
}

function isUniqueViolation(err: unknown): boolean {
  return err instanceof Error && /UNIQUE constraint failed/i.test(err.message);
}

/** SQLite-backed repository for books, using Node's built-in node:sqlite module. */
export class BookRepository {
  private readonly db: DatabaseSync;

  /** @param path file path for the database, or ":memory:" for an in-memory DB */
  constructor(path: string = ":memory:") {
    this.db = new DatabaseSync(path);
    this.db.exec("PRAGMA journal_mode = WAL;");
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        title      TEXT NOT NULL,
        author     TEXT NOT NULL,
        year       INTEGER,
        isbn       TEXT UNIQUE,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_books_author ON books (author COLLATE NOCASE);
    `);
  }

  ping(): boolean {
    const row = this.db.prepare("SELECT 1 AS ok").get() as { ok: number } | undefined;
    return row?.ok === 1;
  }

  /** Lists books ordered by id; optional author filter is a case-insensitive substring match. */
  list(filter: { author?: string } = {}): Book[] {
    if (filter.author !== undefined && filter.author !== "") {
      const escaped = filter.author.replace(/[\\%_]/g, (c) => `\\${c}`);
      const rows = this.db
        .prepare(
          "SELECT * FROM books WHERE author LIKE ? ESCAPE '\\' COLLATE NOCASE ORDER BY id",
        )
        .all(`%${escaped}%`) as unknown as BookRow[];
      return rows.map(toBook);
    }
    const rows = this.db.prepare("SELECT * FROM books ORDER BY id").all() as unknown as BookRow[];
    return rows.map(toBook);
  }

  get(id: number): Book | undefined {
    const row = this.db.prepare("SELECT * FROM books WHERE id = ?").get(id) as unknown as
      | BookRow
      | undefined;
    return row ? toBook(row) : undefined;
  }

  create(input: BookInput): Book {
    const now = new Date().toISOString();
    try {
      const result = this.db
        .prepare(
          `INSERT INTO books (title, author, year, isbn, created_at, updated_at)
           VALUES (?, ?, ?, ?, ?, ?)`,
        )
        .run(input.title, input.author, input.year, input.isbn, now, now);
      return this.get(Number(result.lastInsertRowid))!;
    } catch (err) {
      if (isUniqueViolation(err)) throw new DuplicateIsbnError(input.isbn!);
      throw err;
    }
  }

  /** Replaces all mutable fields of a book. Returns undefined if no such book exists. */
  update(id: number, input: BookInput): Book | undefined {
    const now = new Date().toISOString();
    try {
      const result = this.db
        .prepare(
          `UPDATE books SET title = ?, author = ?, year = ?, isbn = ?, updated_at = ?
           WHERE id = ?`,
        )
        .run(input.title, input.author, input.year, input.isbn, now, id);
      if (Number(result.changes) === 0) return undefined;
      return this.get(id);
    } catch (err) {
      if (isUniqueViolation(err)) throw new DuplicateIsbnError(input.isbn!);
      throw err;
    }
  }

  delete(id: number): boolean {
    const result = this.db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return Number(result.changes) > 0;
  }

  close(): void {
    this.db.close();
  }
}
