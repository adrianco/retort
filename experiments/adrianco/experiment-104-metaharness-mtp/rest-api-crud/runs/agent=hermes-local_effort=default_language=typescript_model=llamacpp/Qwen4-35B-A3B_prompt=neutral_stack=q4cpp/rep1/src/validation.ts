import type { BookInput } from './types';

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; error: string };

/**
 * Validate the body of a create/update request.
 *
 * Rules:
 *  - body must be a JSON object
 *  - title: required, non-empty string
 *  - author: required, non-empty string
 *  - year: optional; when present must be an integer (null clears it)
 *  - isbn: optional; when present must be a string (null clears it)
 *
 * Returns the normalized values on success, or an error message on failure.
 */
export function validateBookInput(body: unknown): ValidationResult {
  if (body === null || typeof body !== 'object' || Array.isArray(body)) {
    return { ok: false, error: 'request body must be a JSON object' };
  }
  const input = body as Record<string, unknown>;

  if (input.title === undefined || input.title === null) {
    return { ok: false, error: 'title is required' };
  }
  if (typeof input.title !== 'string' || input.title.trim() === '') {
    return { ok: false, error: 'title must be a non-empty string' };
  }

  if (input.author === undefined || input.author === null) {
    return { ok: false, error: 'author is required' };
  }
  if (typeof input.author !== 'string' || input.author.trim() === '') {
    return { ok: false, error: 'author must be a non-empty string' };
  }

  let year: number | null = null;
  if (input.year !== undefined && input.year !== null) {
    if (typeof input.year !== 'number' || !Number.isInteger(input.year)) {
      return { ok: false, error: 'year must be an integer' };
    }
    year = input.year;
  }

  let isbn: string | null = null;
  if (input.isbn !== undefined && input.isbn !== null) {
    if (typeof input.isbn !== 'string') {
      return { ok: false, error: 'isbn must be a string' };
    }
    isbn = input.isbn;
  }

  return {
    ok: true,
    value: {
      title: input.title.trim(),
      author: input.author.trim(),
      year,
      isbn,
    },
  };
}

/**
 * Parse a route parameter that must be a positive integer book id.
 * Returns null when the value is missing or not a valid id.
 */
export function parseIdParam(raw: string | string[] | undefined): number | null {
  if (typeof raw !== 'string' || !/^\d+$/.test(raw)) {
    return null;
  }
  const id = Number.parseInt(raw, 10);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}
