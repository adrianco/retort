/**
 * Shared types for the book collection API.
 */

/** A book as stored and returned by the API. */
export interface Book {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

/** Input accepted when creating a book (POST /books). */
export interface CreateBookInput {
  title: string;
  author: string;
  year?: number | null;
  isbn?: string | null;
}

/**
 * Input accepted when updating a book (PUT /books/:id).
 * Only the fields present in the object are applied; omitted fields are left
 * unchanged. An explicit `null` for year/isbn clears the value.
 */
export interface UpdateBookInput {
  title?: string;
  author?: string;
  year?: number | null;
  isbn?: string | null;
}

/** Standard error response body. */
export interface ErrorResponse {
  error: string;
  details?: string;
}