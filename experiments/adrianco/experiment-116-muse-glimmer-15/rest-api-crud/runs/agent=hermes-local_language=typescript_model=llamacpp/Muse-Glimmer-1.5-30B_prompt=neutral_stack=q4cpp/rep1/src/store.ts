import { DatabaseSync } from "node:sqlite";

export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface NewBook {
  title: string;
  author: string;
  year?: number | null;
  isbn?: string | null;
}

export interface BookUpdate {
  title?: string;
  author?: string;
  year?: number | null;
  isbn?: string | null;
}

interface BookRow {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

function toBook(row: BookRow): Book {
  return {
    id: row.id,
    title: row.title,
    author: row.author,
    year: row.year ?? null,
    isbn: row.isbn ?? null,
  };
}

/**
 * SQLite-backed book storage, using Node's built-in `node:sqlite`
 * (no native dependencies). Pass ":memory:" for ephemeral storage.
 */
export class BookStore {
  private readonly db: DatabaseSync;

  constructor(path: string) {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id    INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year  INTEGER,
        isbn  TEXT
      )
    `);
  }

  create(input: NewBook): Book {
    const info = this.db
      .prepare(
        "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
      )
      .run(input.title, input.author, input.year ?? null, input.isbn ?? null);
    const book = this.get(Number(info.lastInsertRowid));
    if (!book) throw new Error("Failed to read back newly created book");
    return book;
  }

  list(author?: string): Book[] {
    if (author !== undefined && author !== "") {
      // Case-insensitive substring match, escaping LIKE metacharacters.
      const escaped = author.replace(/[\\%_]/g, (c) => `\\${c}`);
      return this.db
        .prepare(
          "SELECT * FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id",
        )
        .all(`%${escaped}%`)
        .map((row) => toBook(row as unknown as BookRow));
    }
    return this.db
      .prepare("SELECT * FROM books ORDER BY id")
      .all()
      .map((row) => toBook(row as unknown as BookRow));
  }

  get(id: number): Book | undefined {
    const row = this.db.prepare("SELECT * FROM books WHERE id = ?").get(id);
    return row ? toBook(row as unknown as BookRow) : undefined;
  }

  update(id: number, patch: BookUpdate): Book | undefined {
    const existing = this.get(id);
    if (!existing) return undefined;
    const merged: Book = {
      ...existing,
      ...(patch.title !== undefined ? { title: patch.title } : {}),
      ...(patch.author !== undefined ? { author: patch.author } : {}),
      ...(patch.year !== undefined ? { year: patch.year } : {}),
      ...(patch.isbn !== undefined ? { isbn: patch.isbn } : {}),
    };
    this.db
      .prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
      .run(merged.title, merged.author, merged.year, merged.isbn, id);
    return merged;
  }

  delete(id: number): boolean {
    const info = this.db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return info.changes > 0;
  }

  close(): void {
    this.db.close();
  }
}
