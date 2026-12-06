import { DatabaseSync } from 'node:sqlite';
import * as path from 'node:path';
import * as fs from 'node:fs';

export interface BookRow {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

const DEFAULT_DB_PATH = path.join(process.cwd(), 'books.db');

let db: DatabaseSync | null = null;
let dbPath: string = DEFAULT_DB_PATH;

export function getDb(): DatabaseSync {
  if (!db) {
    db = openDatabase(dbPath);
  }
  return db;
}

export function openDatabase(file: string): DatabaseSync {
  const database = new DatabaseSync(file);
  database.exec(`
    CREATE TABLE IF NOT EXISTS books (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      author TEXT NOT NULL,
      year INTEGER,
      isbn TEXT
    )
  `);
  return database;
}

/** Open (or reopen) the database at a specific path — used by tests for isolation. */
export function useDatabase(file: string): DatabaseSync {
  if (db) {
    db.close();
    db = null;
  }
  dbPath = file;
  return getDb();
}

/** Close the current database connection (e.g. after tests). */
export function closeDatabase(): void {
  if (db) {
    db.close();
    db = null;
  }
}

export function resetDatabase(): void {
  getDb().exec('DELETE FROM books');
}

export function listBooks(author?: string): BookRow[] {
  const database = getDb();
  if (author && author.trim() !== '') {
    const stmt = database.prepare(
      'SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE ? ORDER BY id'
    );
    return stmt.all(`%${author.trim().toLowerCase()}%`) as unknown as BookRow[];
  }
  const stmt = database.prepare('SELECT id, title, author, year, isbn FROM books ORDER BY id');
  return stmt.all() as unknown as BookRow[];
}

export function getBook(id: number): BookRow | undefined {
  const stmt = getDb().prepare('SELECT id, title, author, year, isbn FROM books WHERE id = ?');
  const row = stmt.get(id) as unknown as BookRow | undefined;
  return row;
}

export function insertBook(title: string, author: string, year: number | null, isbn: string | null): BookRow {
  const stmt = getDb().prepare('INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)');
  const result = stmt.run(title, author, year, isbn);
  return getBook(Number(result.lastInsertRowid))!;
}

export function updateBook(
  id: number,
  fields: { title?: string; author?: string; year?: number | null; isbn?: string | null }
): BookRow | undefined {
  const sets: string[] = [];
  const params: (string | number | null)[] = [];
  if (fields.title !== undefined) { sets.push('title = ?'); params.push(fields.title); }
  if (fields.author !== undefined) { sets.push('author = ?'); params.push(fields.author); }
  if (fields.year !== undefined) { sets.push('year = ?'); params.push(fields.year); }
  if (fields.isbn !== undefined) { sets.push('isbn = ?'); params.push(fields.isbn); }
  if (sets.length === 0) {
    return getBook(id);
  }
  params.push(id);
  const stmt = getDb().prepare(`UPDATE books SET ${sets.join(', ')} WHERE id = ?`);
  const result = stmt.run(...params);
  if (result.changes === 0) return undefined;
  return getBook(id);
}

export function deleteBook(id: number): boolean {
  const stmt = getDb().prepare('DELETE FROM books WHERE id = ?');
  const result = stmt.run(id);
  return result.changes > 0;
}
