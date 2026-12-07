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
 * Fields accepted when creating (POST) or updating (PUT) a book.
 * `title` and `author` are required; `year` and `isbn` are optional.
 */
export interface BookInput {
  title: string;
  author: string;
  year?: number | null;
  isbn?: string | null;
}
