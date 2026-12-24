import { DatabaseSync } from "node:sqlite";

export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export class BookStore {
  private db: DatabaseSync;

  constructor(path: string = ":memory:") {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year INTEGER,
        isbn TEXT
      );
      CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);
    `);
  }

  create(input: BookInput): Book {
    const r = this.db
      .prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")
      .run(input.title, input.author, input.year, input.isbn);
    return { id: Number(r.lastInsertRowid), ...input };
  }

  list(author?: string): Book[] {
    if (author !== undefined) {
      return this.db
        .prepare("SELECT * FROM books WHERE author = ? COLLATE NOCASE ORDER BY id")
        .all(author) as unknown as Book[];
    }
    return this.db.prepare("SELECT * FROM books ORDER BY id").all() as unknown as Book[];
  }

  get(id: number): Book | undefined {
    return this.db.prepare("SELECT * FROM books WHERE id = ?").get(id) as unknown as Book | undefined;
  }

  update(id: number, input: BookInput): Book | undefined {
    const r = this.db
      .prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
      .run(input.title, input.author, input.year, input.isbn, id);
    return r.changes ? { id, ...input } : undefined;
  }

  delete(id: number): boolean {
    return this.db.prepare("DELETE FROM books WHERE id = ?").run(id).changes > 0;
  }

  close(): void {
    this.db.close();
  }
}
