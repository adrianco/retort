import { BookUpdate, NewBook } from './db';

export type ParseResult<T> = { ok: true; value: T } | { ok: false; errors: string[] };

const UPDATE_FIELDS = ['title', 'author', 'year', 'isbn'] as const;

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseRequiredString(value: unknown, field: string, errors: string[]): string | undefined {
  if (typeof value !== 'string' || value.trim() === '') {
    errors.push(`${field} is required and must be a non-empty string`);
    return undefined;
  }
  return value.trim();
}

/** Accepts integers as numbers or digit strings; returns null when invalid. */
function coerceInteger(value: unknown): number | null {
  if (typeof value === 'number' && Number.isInteger(value)) return value;
  if (typeof value === 'string' && /^-?\d+$/.test(value.trim())) return Number(value.trim());
  return null;
}

/**
 * Validate and normalise the body of POST /books.
 * `title` and `author` are required; `year` and `isbn` are optional.
 * A missing/empty body is treated as `{}` so the required-field errors surface.
 */
export function parseCreateBody(body: unknown): ParseResult<NewBook> {
  const src = body === undefined || body === null ? {} : body;
  if (!isPlainObject(src)) {
    return { ok: false, errors: ['request body must be a JSON object'] };
  }
  const errors: string[] = [];

  const title = parseRequiredString(src.title, 'title', errors);
  const author = parseRequiredString(src.author, 'author', errors);

  let year: number | null = null;
  if (src.year !== undefined && src.year !== null) {
    const parsed = coerceInteger(src.year);
    if (parsed === null) {
      errors.push('year must be an integer');
    } else {
      year = parsed;
    }
  }

  let isbn: string | null = null;
  if (src.isbn !== undefined && src.isbn !== null) {
    if (typeof src.isbn !== 'string' || src.isbn.trim() === '') {
      errors.push('isbn must be a non-empty string');
    } else {
      isbn = src.isbn.trim();
    }
  }

  if (errors.length > 0 || title === undefined || author === undefined) {
    return { ok: false, errors };
  }
  return { ok: true, value: { title, author, year, isbn } };
}

/**
 * Validate and normalise the body of PUT /books/{id}.
 * Every field is optional, but at least one must be present.
 * `year: null` / `isbn: null` explicitly clear the stored value.
 */
export function parseUpdateBody(body: unknown): ParseResult<BookUpdate> {
  const src = body === undefined || body === null ? {} : body;
  if (!isPlainObject(src)) {
    return { ok: false, errors: ['request body must be a JSON object'] };
  }
  const errors: string[] = [];
  const update: BookUpdate = {};

  if (src.title !== undefined) {
    const title = parseRequiredString(src.title, 'title', errors);
    if (title !== undefined) update.title = title;
  }
  if (src.author !== undefined) {
    const author = parseRequiredString(src.author, 'author', errors);
    if (author !== undefined) update.author = author;
  }
  if (src.year !== undefined) {
    if (src.year === null) {
      update.year = null;
    } else {
      const parsed = coerceInteger(src.year);
      if (parsed === null) {
        errors.push('year must be an integer');
      } else {
        update.year = parsed;
      }
    }
  }
  if (src.isbn !== undefined) {
    if (src.isbn === null) {
      update.isbn = null;
    } else if (typeof src.isbn !== 'string' || src.isbn.trim() === '') {
      errors.push('isbn must be a non-empty string');
    } else {
      update.isbn = src.isbn.trim();
    }
  }

  if (errors.length > 0) return { ok: false, errors };
  if (!UPDATE_FIELDS.some((field) => src[field] !== undefined)) {
    return { ok: false, errors: ['at least one of title, author, year, isbn must be provided'] };
  }
  return { ok: true, value: update };
}
