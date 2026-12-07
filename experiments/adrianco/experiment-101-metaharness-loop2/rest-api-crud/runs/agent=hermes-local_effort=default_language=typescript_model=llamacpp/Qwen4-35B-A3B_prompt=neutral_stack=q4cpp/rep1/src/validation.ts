import type { BookInput, BookPatch } from './types.js';

export type ParseResult<T> = { ok: true; value: T } | { ok: false; errors: string[] };

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Required non-empty string field.
 * Returns the trimmed value, or null after pushing exactly one error.
 */
function parseRequiredString(
  body: Record<string, unknown>,
  field: string,
  errors: string[],
): string | null {
  const value = body[field];
  if (value === undefined || value === null) {
    errors.push(`${field} is required`);
    return null;
  }
  if (typeof value !== 'string') {
    errors.push(`${field} must be a string`);
    return null;
  }
  const trimmed = value.trim();
  if (trimmed.length === 0) {
    errors.push(`${field} must be a non-empty string`);
    return null;
  }
  return trimmed;
}

/**
 * Optional string field: absent -> undefined, null -> null (clear),
 * non-empty string -> trimmed string. Invalid values push an error.
 */
function parseOptionalString(
  body: Record<string, unknown>,
  field: string,
  errors: string[],
): string | null | undefined {
  const value = body[field];
  if (value === undefined) return undefined;
  if (value === null) return null;
  if (typeof value !== 'string') {
    errors.push(`${field} must be a string`);
    return undefined;
  }
  const trimmed = value.trim();
  if (trimmed.length === 0) {
    errors.push(`${field} must be a non-empty string`);
    return undefined;
  }
  return trimmed;
}

/**
 * Optional year field: accepts an integer or an all-digits string,
 * converts to a number, null clears the field.
 */
function parseYear(
  body: Record<string, unknown>,
  field: string,
  errors: string[],
): number | null | undefined {
  const value = body[field];
  if (value === undefined) return undefined;
  if (value === null) return null;
  let num: number;
  if (typeof value === 'number') {
    num = value;
  } else if (typeof value === 'string' && /^\d+$/.test(value.trim())) {
    num = Number(value.trim());
  } else {
    errors.push(`${field} must be an integer`);
    return undefined;
  }
  if (!Number.isInteger(num) || num < 0 || num > 2100) {
    errors.push(`${field} must be an integer between 0 and 2100`);
    return undefined;
  }
  return num;
}

/** Validate a POST /books body. `title` and `author` are required. */
export function parseCreateBook(body: unknown): ParseResult<BookInput> {
  const errors: string[] = [];
  if (!isPlainObject(body)) {
    return { ok: false, errors: ['request body must be a JSON object'] };
  }
  const title = parseRequiredString(body, 'title', errors);
  const author = parseRequiredString(body, 'author', errors);
  const year = parseYear(body, 'year', errors);
  const isbn = parseOptionalString(body, 'isbn', errors);
  if (errors.length > 0) {
    return { ok: false, errors };
  }
  return {
    ok: true,
    value: {
      title: title as string,
      author: author as string,
      year: year === undefined ? null : year,
      isbn: isbn === undefined ? null : isbn,
    },
  };
}

/**
 * Validate a PUT /books/{id} body. All fields are optional (merge-patch
 * semantics); a present title/author must be a non-empty string, and
 * year/isbn may be null to clear them.
 */
export function parseUpdateBook(body: unknown): ParseResult<BookPatch> {
  const errors: string[] = [];
  const source = body === undefined ? {} : body;
  if (!isPlainObject(source)) {
    return { ok: false, errors: ['request body must be a JSON object'] };
  }
  const patch: BookPatch = {};

  if ('title' in source) {
    const value = source['title'];
    if (typeof value !== 'string' || value.trim().length === 0) {
      errors.push('title must be a non-empty string');
    } else {
      patch.title = value.trim();
    }
  }
  if ('author' in source) {
    const value = source['author'];
    if (typeof value !== 'string' || value.trim().length === 0) {
      errors.push('author must be a non-empty string');
    } else {
      patch.author = value.trim();
    }
  }
  if ('year' in source) {
    const year = parseYear(source, 'year', errors);
    if (year !== undefined) patch.year = year;
  }
  if ('isbn' in source) {
    const isbn = parseOptionalString(source, 'isbn', errors);
    if (isbn !== undefined) patch.isbn = isbn;
  }

  if (errors.length > 0) {
    return { ok: false, errors };
  }
  return { ok: true, value: patch };
}
