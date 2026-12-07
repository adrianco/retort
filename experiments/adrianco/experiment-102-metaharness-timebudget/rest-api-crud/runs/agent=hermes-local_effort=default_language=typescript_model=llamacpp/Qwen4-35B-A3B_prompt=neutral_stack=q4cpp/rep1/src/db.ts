import { DatabaseSync } from "node:sqlite";

/**
 * A book record as stored in SQLite and returned by the API.
 */
export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/**
 * The writable fields of a book (everything except the generated id).
 */
export type BookInput = Omit<Book, "id">;

/**
 * Thin data-access layer over node:sqlite (Node's built-in SQLite,
 * no native dependencies).
 */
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
      )
    `);
  }

  /**
   * List all books, optionally filtered to those whose author contains
   * `authorFilter` (case-insensitive substring match).
   */
  list(authorFilter?: string): Book[] {
    if (authorFilter === undefined || authorFilter === "") {
      const rows = this.db
        .prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id")
        .all() as Array<Record<string, unknown>>;
      return rows.map(rowToBook);
    }
    // Escape LIKE wildcards so user input is matched literally, while
    // SQLite's LIKE remains case-insensitive for ASCII.
    const escaped = authorFilter.replace(/[%_\\]/g, (c) => `\\${c}`);
    const rows = this.db
        .prepare(
          "SELECT id, title, author, year, isbn FROM books " +
            "WHERE author LIKE '%' || ? || '%' ESCAPE '\\' ORDER BY id",
        )
        .all(escaped) as Array<Record<string, unknown>>;
    return rows.map(rowToBook);
  }

  /** Get a single book by id, or undefined if it does not exist. */
  get(id: number): Book | undefined {
    const row = this.db
      .prepare("SELECT id, title, author, year, isbn FROM books WHERE id = ?")
      .get(id) as Record<string, unknown> | undefined;
    return row ? rowToBook(row) : undefined;
  }

  /** Insert a new book and return it with its generated id. */
  create(input: BookInput): Book {
    const result = this.db
      .prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")
      .run(input.title, input.author, input.year, input.isbn);
    return { id: Number(result.lastInsertRowid), ...input };
  }

  /**
   * Replace the mutable fields of an existing book.
   * Returns the updated book, or undefined if the id does not exist.
   */
  update(id: number, input: BookInput): Book | undefined {
    const result = this.db
      .prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
      .run(input.title, input.author, input.year, input.isbn, id);
    if (Number(result.changes) === 0) return undefined;
    return this.get(id);
  }

  /** Delete a book. Returns true if a row was removed. */
  delete(id: number): boolean {
    const result = this.db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return Number(result.changes) > 0;
  }

  close(): void {
    this.db.close();
  }
}

function rowToBook(row: Record<string, unknown>): Book {
  return {
    id: Number(row["id"]),
    title: String(row["title"]),
    author: String(row["author"]),
    year: row["year"] === null || row["year"] === undefined ? null : Number(row["year"]),
    isbn: row["isbn"] === null || row["isbn"] === undefined ? null : String(row["isbn"]),
  };
}