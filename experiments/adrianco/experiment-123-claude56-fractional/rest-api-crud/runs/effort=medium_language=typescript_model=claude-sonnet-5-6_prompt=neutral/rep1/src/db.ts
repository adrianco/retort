import { DatabaseSync } from "node:sqlite";
import type { BookInput } from "./validation.js";

export interface Book extends BookInput {
  id: number;
}

export function createStore(path: string) {
  const db = new DatabaseSync(path);
  db.exec(`CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT
  )`);

  const get = (id: number): Book | undefined => {
    const row = db.prepare("SELECT * FROM books WHERE id = ?").get(id);
    return row && ({ ...row } as unknown as Book);
  };

  return {
    get,
    list(author?: string): Book[] {
      const rows =
        author === undefined
          ? db.prepare("SELECT * FROM books ORDER BY id").all()
          : db.prepare("SELECT * FROM books WHERE author = ? ORDER BY id").all(author);
      return rows.map((row) => ({ ...row }) as unknown as Book);
    },
    create({ title, author, year, isbn }: BookInput): Book {
      const result = db
        .prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")
        .run(title, author, year, isbn);
      return get(Number(result.lastInsertRowid))!;
    },
    update(id: number, { title, author, year, isbn }: BookInput): Book | undefined {
      db.prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")
        .run(title, author, year, isbn, id);
      return get(id);
    },
    delete(id: number): boolean {
      return db.prepare("DELETE FROM books WHERE id = ?").run(id).changes > 0;
    },
    ping(): void {
      db.prepare("SELECT 1").get();
    },
    close(): void {
      db.close();
    },
  };
}

export type Store = ReturnType<typeof createStore>;
