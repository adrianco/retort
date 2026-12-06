import Database from 'better-sqlite3';
import type { Database as DBType } from 'better-sqlite3';
import path from 'path';

const dbPath = path.join(__dirname, '..', 'books.db');
const db = new Database(dbPath) as DBType;

// Enable WAL mode for better concurrent access
db.pragma('journal_mode = WAL');

// Create books table if it doesn't exist
db.exec(`
  CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT UNIQUE
  )
`);

export default db;
