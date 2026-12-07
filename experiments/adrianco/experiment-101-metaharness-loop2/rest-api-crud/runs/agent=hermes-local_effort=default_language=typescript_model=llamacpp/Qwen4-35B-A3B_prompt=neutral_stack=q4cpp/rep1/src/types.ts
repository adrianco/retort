/**
 * Shared domain types for the book collection API.
 */

/** A book as stored and returned by the API. */
export interface Book {
  id: number;
  title: string;
  author: string;
  /** Publication year, or null when unknown. */
  year: number | null;
  /** ISBN, or null when not provided. Unique across the collection when set. */
  isbn: string | null;
}

/** Validated input for creating a book. */
export interface BookInput {
  title: string;
  author: string;
  year?: number | null;
  isbn?: string | null;
}

/**
 * Validated partial input for updating a book.
 * A present key with value null explicitly clears the nullable field.
 */
export type BookPatch = {
  title?: string;
  author?: string;
  year?: number | null;
  isbn?: string | null;
};
