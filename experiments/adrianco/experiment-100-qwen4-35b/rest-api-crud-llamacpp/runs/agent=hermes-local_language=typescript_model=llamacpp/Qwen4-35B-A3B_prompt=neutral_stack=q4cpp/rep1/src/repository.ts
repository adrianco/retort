import { Database } from 'better-sqlite3';
import { getDb } from './db';
import { Book, CreateBookInput, UpdateBookInput } from './types';

interface BookRow {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
  created_at: string;
  updated_at: string;
}

function rowToBook(row: BookRow): Book {
  return {
    id: row.id,
    title: row.title,
    author: row.author,
    year: row.year,
    isbn: row.isbn
  };
}

export function createBook(input: CreateBookInput, database?: Database): Book {
  const db = database || getDb();

  const stmt = db.prepare(`
    INSERT INTO books (title, author, year, isbn)
    VALUES (@title, @author, @year, @isbn)
  `);

  const result = stmt.run({
    title: input.title,
    author: input.author,
    year: input.year ?? null,
    isbn: input.isbn ?? null
  });

  return getBookById(result.lastInsertRowid as number, db)!;
}

export function getAllBooks(authorFilter?: string, database?: Database): Book[] {
  const db = database || getDb();

  let query = 'SELECT * FROM books';
  const params: any[] = [];

  if (authorFilter) {
    query += ' WHERE author LIKE ?';
    params.push(`%${authorFilter}%`);
  }

  query += ' ORDER BY id';

  const stmt = db.prepare(query);
  const rows = stmt.all(...params) as BookRow[];

  return rows.map(rowToBook);
}

export function getBookById(id: number, database?: Database): Book | null {
  const db = database || getDb();

  const stmt = db.prepare('SELECT * FROM books WHERE id = ?');
  const row = stmt.get(id) as BookRow | undefined;

  return row ? rowToBook(row) : null;
}

export function updateBook(id: number, input: UpdateBookInput, database?: Database): Book | null {
  const db = database || getDb();

  const existing = getBookById(id, db);
  if (!existing) {
    return null;
  }

  const updates: string[] = [];
  const params: any[] = [];

  if (input.title !== undefined) {
    updates.push('title = ?');
    params.push(input.title);
  }
  if (input.author !== undefined) {
    updates.push('author = ?');
    params.push(input.author);
  }
  if (input.year !== undefined) {
    updates.push('year = ?');
    params.push(input.year);
  }
  if (input.isbn !== undefined) {
    updates.push('isbn = ?');
    params.push(input.isbn);
  }

  if (updates.length === 0) {
    return existing;
  }

  updates.push(`updated_at = datetime('now')`);
  params.push(id);

  const stmt = db.prepare(`
    UPDATE books
    SET ${updates.join(', ')}
    WHERE id = ?
  `);

  stmt.run(...params);

  return getBookById(id, db);
}

export function deleteBook(id: number, database?: Database): boolean {
  const db = database || getDb();

  const stmt = db.prepare('DELETE FROM books WHERE id = ?');
  const result = stmt.run(id);

  return result.changes > 0;
}