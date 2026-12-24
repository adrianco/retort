import { DatabaseSync } from "node:sqlite";

export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface Book extends BookInput {
  id: number;
}

const COLUMNS = "id, title, author, year, isbn";

export class BookStore {
  private readonly db: DatabaseSync;

  /** @param path SQLite file path, or ":memory:" for a throwaway database. */
  constructor(path: string) {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT NOT NULL,
        author TEXT NOT NULL,
        year   INTEGER,
        isbn   TEXT
      );
      CREATE INDEX IF NOT EXISTS idx_books_author ON books (author COLLATE NOCASE);
    `);
  }

  create({ title, author, year, isbn }: BookInput): Book {
    const row = this.db
      .prepare(`INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?) RETURNING ${COLUMNS}`)
      .get(title, author, year, isbn);
    return toBook(row)!;
  }

  list(author?: string): Book[] {
    const rows =
      author === undefined
        ? this.db.prepare(`SELECT ${COLUMNS} FROM books ORDER BY id`).all()
        : this.db
            .prepare(`SELECT ${COLUMNS} FROM books WHERE author = ? COLLATE NOCASE ORDER BY id`)
            .all(author);
    return rows.map((row) => toBook(row)!);
  }

  get(id: number): Book | undefined {
    return toBook(this.db.prepare(`SELECT ${COLUMNS} FROM books WHERE id = ?`).get(id));
  }

  update(id: number, { title, author, year, isbn }: BookInput): Book | undefined {
    const row = this.db
      .prepare(`UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ? RETURNING ${COLUMNS}`)
      .get(title, author, year, isbn, id);
    return toBook(row);
  }

  delete(id: number): boolean {
    return Number(this.db.prepare("DELETE FROM books WHERE id = ?").run(id).changes) > 0;
  }

  /** Throws if the database is not usable. */
  ping(): void {
    this.db.prepare("SELECT 1").get();
  }

  close(): void {
    this.db.close();
  }
}

function toBook(row: unknown): Book | undefined {
  return row === undefined ? undefined : { ...(row as Book) };
}
