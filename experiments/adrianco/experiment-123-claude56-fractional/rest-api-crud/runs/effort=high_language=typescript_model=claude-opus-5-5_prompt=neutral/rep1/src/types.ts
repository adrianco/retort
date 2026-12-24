export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
  createdAt: string;
  updatedAt: string;
}

/** Validated input used to create or replace a book. */
export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}
