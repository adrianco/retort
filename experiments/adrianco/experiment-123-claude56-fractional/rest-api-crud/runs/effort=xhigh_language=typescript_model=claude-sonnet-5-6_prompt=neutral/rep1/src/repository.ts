import { DatabaseSync, type SQLOutputValue } from "node:sqlite";

export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface Book extends BookInput {
  id: number;
}

type Row = Record<string, SQLOutputValue>;

const COLUMNS = "id, title, author, year, isbn";

/** Key used to compare author names regardless of case (including non-ASCII). */
function authorKey(author: string): string {
  return author.normalize("NFC").toLowerCase();
}

function toBook(row: Row): Book {
  return {
    id: row.id as number,
    title: row.title as string,
    author: row.author as string,
    year: row.year as number | null,
    isbn: row.isbn as string | null,
  };
}

export class BookRepository {
  readonly #db: DatabaseSync;

  /** @param path SQLite database file, or ":memory:" for a throwaway database. */
  constructor(path: string) {
    this.#db = new DatabaseSync(path);
    this.#db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        title      TEXT NOT NULL,
        author     TEXT NOT NULL,
        author_key TEXT NOT NULL,
        year       INTEGER,
        isbn       TEXT
      );
      CREATE INDEX IF NOT EXISTS books_author_key ON books (author_key);
    `);
  }

  create({ title, author, year, isbn }: BookInput): Book {
    // .all() rather than .get() so the write runs to completion and errors surface.
    const [row] = this.#db
      .prepare(
        `INSERT INTO books (title, author, author_key, year, isbn)
         VALUES (?, ?, ?, ?, ?) RETURNING ${COLUMNS}`,
      )
      .all(title, author, authorKey(author), year, isbn);
    return toBook(row!);
  }

  list(author?: string): Book[] {
    const rows =
      author === undefined
        ? this.#db.prepare(`SELECT ${COLUMNS} FROM books ORDER BY id`).all()
        : this.#db
            .prepare(`SELECT ${COLUMNS} FROM books WHERE author_key = ? ORDER BY id`)
            .all(authorKey(author));
    return rows.map(toBook);
  }

  get(id: number): Book | undefined {
    const row = this.#db.prepare(`SELECT ${COLUMNS} FROM books WHERE id = ?`).get(id);
    return row && toBook(row);
  }

  /** Replaces every field of a book. Returns undefined if there is no such book. */
  update(id: number, { title, author, year, isbn }: BookInput): Book | undefined {
    const [row] = this.#db
      .prepare(
        `UPDATE books SET title = ?, author = ?, author_key = ?, year = ?, isbn = ?
         WHERE id = ? RETURNING ${COLUMNS}`,
      )
      .all(title, author, authorKey(author), year, isbn, id);
    return row && toBook(row);
  }

  /** Returns false if there is no such book. */
  delete(id: number): boolean {
    const { changes } = this.#db.prepare("DELETE FROM books WHERE id = ?").run(id);
    return Number(changes) > 0;
  }

  /** Throws if the database cannot be queried. */
  ping(): void {
    this.#db.prepare("SELECT 1 FROM books LIMIT 1").get();
  }

  close(): void {
    this.#db.close();
  }
}
