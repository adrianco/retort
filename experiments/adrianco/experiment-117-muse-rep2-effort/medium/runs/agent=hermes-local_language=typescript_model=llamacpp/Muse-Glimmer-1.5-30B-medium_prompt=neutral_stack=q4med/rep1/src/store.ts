import { DatabaseSync } from "node:sqlite";

export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface BookInput {
  title?: unknown;
  author?: unknown;
  year?: unknown;
  isbn?: unknown;
}

/** Storage abstraction so tests can use a throwaway database. */
export interface BookStore {
  create(input: Required<Pick<Book, "title" | "author">> & Pick<Book, "year" | "isbn">): Book;
  list(authorFilter?: string): Book[];
  getById(id: number): Book | undefined;
  update(id: number, patch: Partial<Pick<Book, "title" | "author" | "year" | "isbn">>): Book | undefined;
  delete(id: number): boolean;
  close(): void;
}

interface Row {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export class SqliteBookStore implements BookStore {
  private readonly db: DatabaseSync;

  constructor(path = "books.db") {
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

  create(input: Required<Pick<Book, "title" | "author">> & Pick<Book, "year" | "isbn">): Book {
    const info = this.db
      .prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")
      .run(input.title, input.author, input.year ?? null, input.isbn ?? null);
    const id = Number(info.lastInsertRowid);
    const book = this.getById(id);
    if (!book) throw new Error(`Failed to create book (id ${id})`);
    return book;
  }

  list(authorFilter?: string): Book[] {
    if (authorFilter) {
      // Case-insensitive substring match; ESCAPE guards LIKE wildcards in input.
      const pattern = `%${authorFilter.replace(/[%_\\]/g, (c) => `\\${c}`)}%`;
      const rows = this.db
        .prepare("SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE LOWER(?) ESCAPE '\\' ORDER BY id")
        .all(pattern) as unknown as Row[];
      return rows.map(toBook);
    }
    const rows = this.db.prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id").all() as unknown as Row[];
    return rows.map(toBook);
  }

  getById(id: number): Book | undefined {
    const row = this.db
      .prepare("SELECT id, title, author, year, isbn FROM books WHERE id = ?")
      .get(id) as Row | undefined;
    return row ? toBook(row) : undefined;
  }

  update(
    id: number,
    patch: Partial<Pick<Book, "title" | "author" | "year" | "isbn">>,
  ): Book | undefined {
    const existing = this.getById(id);
    if (!existing) return undefined;
    const next: Book = { ...existing, ...patch };
    this.db
      .prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
      .run(next.title, next.author, next.year, next.isbn, id);
    return this.getById(id);
  }

  delete(id: number): boolean {
    const info = this.db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return Number(info.changes) > 0;
  }

  close(): void {
    this.db.close();
  }
}

function toBook(row: Row): Book {
  return { id: row.id, title: row.title, author: row.author, year: row.year, isbn: row.isbn };
}
