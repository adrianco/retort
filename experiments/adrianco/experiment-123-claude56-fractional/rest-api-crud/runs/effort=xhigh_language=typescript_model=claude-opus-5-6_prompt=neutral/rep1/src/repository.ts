import { mkdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { DatabaseSync, type StatementSync } from 'node:sqlite';
import type { BookInput } from './validation.ts';

export interface Book extends BookInput {
  id: number;
}

const COLUMNS = 'id, title, author, year, isbn';

/** SQLite-backed storage for books. Pass ':memory:' for a throwaway database. */
export class BookRepository {
  readonly #db: DatabaseSync;
  readonly #insert: StatementSync;
  readonly #selectAll: StatementSync;
  readonly #selectByAuthor: StatementSync;
  readonly #selectById: StatementSync;
  readonly #update: StatementSync;
  readonly #delete: StatementSync;
  readonly #ping: StatementSync;

  constructor(path: string) {
    if (path !== ':memory:') mkdirSync(dirname(path), { recursive: true });

    this.#db = new DatabaseSync(path);
    // AUTOINCREMENT guarantees the ID of a deleted book is never reused.
    this.#db.exec(`
      CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT NOT NULL,
        author TEXT NOT NULL,
        year   INTEGER,
        isbn   TEXT
      )
    `);
    // SQLite's own lower() and LIKE only fold ASCII, which would make
    // "émile zola" miss "Émile Zola".
    this.#db.function('fold', { deterministic: true }, (text) =>
      String(text).normalize('NFC').toLowerCase(),
    );

    this.#insert = this.#db.prepare(
      `INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?) RETURNING ${COLUMNS}`,
    );
    this.#selectAll = this.#db.prepare(`SELECT ${COLUMNS} FROM books ORDER BY id`);
    this.#selectByAuthor = this.#db.prepare(
      `SELECT ${COLUMNS} FROM books WHERE instr(fold(author), fold(?)) > 0 ORDER BY id`,
    );
    this.#selectById = this.#db.prepare(`SELECT ${COLUMNS} FROM books WHERE id = ?`);
    this.#update = this.#db.prepare(
      `UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ? RETURNING ${COLUMNS}`,
    );
    this.#delete = this.#db.prepare('DELETE FROM books WHERE id = ?');
    this.#ping = this.#db.prepare('SELECT 1 FROM books LIMIT 1');
  }

  create({ title, author, year, isbn }: BookInput): Book {
    return this.#insert.get(title, author, year, isbn) as unknown as Book;
  }

  /** Lists books, optionally only those whose author contains `author` (case-insensitive). */
  list(author?: string): Book[] {
    const rows = author ? this.#selectByAuthor.all(author) : this.#selectAll.all();
    return rows as unknown as Book[];
  }

  get(id: number): Book | undefined {
    return this.#selectById.get(id) as unknown as Book | undefined;
  }

  /** Replaces every field of a book. Returns undefined if it doesn't exist. */
  update(id: number, { title, author, year, isbn }: BookInput): Book | undefined {
    return this.#update.get(title, author, year, isbn, id) as unknown as Book | undefined;
  }

  /** Returns whether there was a book to delete. */
  delete(id: number): boolean {
    return this.#delete.run(id).changes > 0;
  }

  /** Throws if the database can't be queried. */
  ping(): void {
    this.#ping.get();
  }

  close(): void {
    this.#db.close();
  }
}
