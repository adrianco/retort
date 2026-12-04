import { DatabaseSync } from "node:sqlite";
import type { BookInput } from "./validation.js";

export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

interface BookRow {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export class BookRepository {
  private readonly db: DatabaseSync;

  constructor(path: string = ":memory:") {
    this.db = new DatabaseSync(path);
    this.db.exec("PRAGMA journal_mode = WAL;");
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT NOT NULL,
        author TEXT NOT NULL,
        year   INTEGER,
        isbn   TEXT
      );
      CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);
    `);
  }

  create(input: BookInput): Book {
    const result = this.db
      .prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")
      .run(input.title, input.author, input.year, input.isbn);
    return this.get(Number(result.lastInsertRowid)) as Book;
  }

  get(id: number): Book | null {
    const row = this.db
      .prepare("SELECT id, title, author, year, isbn FROM books WHERE id = ?")
      .get(id) as BookRow | undefined;
    return row ? toBook(row) : null;
  }

  list(author?: string): Book[] {
    const rows = author === undefined
      ? (this.db.prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id").all() as unknown as BookRow[])
      : (this.db
          .prepare("SELECT id, title, author, year, isbn FROM books WHERE author = ? COLLATE NOCASE ORDER BY id")
          .all(author) as unknown as BookRow[]);
    return rows.map(toBook);
  }

  update(id: number, input: BookInput): Book | null {
    const result = this.db
      .prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
      .run(input.title, input.author, input.year, input.isbn, id);
    if (Number(result.changes) === 0) return null;
    return this.get(id);
  }

  delete(id: number): boolean {
    const result = this.db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return Number(result.changes) > 0;
  }

  ping(): boolean {
    this.db.prepare("SELECT 1").get();
    return true;
  }

  close(): void {
    this.db.close();
  }
}

function toBook(row: BookRow): Book {
  return { id: row.id, title: row.title, author: row.author, year: row.year, isbn: row.isbn };
}
