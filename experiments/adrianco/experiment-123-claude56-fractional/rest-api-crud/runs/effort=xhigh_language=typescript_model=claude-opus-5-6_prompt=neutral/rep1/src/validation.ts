/** The client-supplied fields of a book. */
export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface FieldError {
  field: string;
  message: string;
}

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; errors: FieldError[] };

export const MIN_YEAR = 0;
export const MAX_YEAR = 9999;

/**
 * Validates a request body, reporting every problem at once rather than just
 * the first. Unknown fields are ignored so that a client can PUT back a book
 * it previously fetched, `id` included.
 */
export function validateBook(body: unknown): ValidationResult {
  if (typeof body !== 'object' || body === null || Array.isArray(body)) {
    return { ok: false, errors: [{ field: 'body', message: 'must be a JSON object' }] };
  }

  const input = body as Record<string, unknown>;
  const errors: FieldError[] = [];

  const requiredString = (field: string): string => {
    const value = input[field];
    if (value === undefined || value === null) {
      errors.push({ field, message: 'is required' });
    } else if (typeof value !== 'string') {
      errors.push({ field, message: 'must be a string' });
    } else if (value.trim() === '') {
      errors.push({ field, message: 'must not be blank' });
    } else {
      return value.trim();
    }
    return '';
  };

  const optionalYear = (field: string): number | null => {
    const value = input[field];
    if (value === undefined || value === null) return null;
    if (
      typeof value === 'number' &&
      Number.isInteger(value) &&
      value >= MIN_YEAR &&
      value <= MAX_YEAR
    ) {
      return value;
    }
    errors.push({ field, message: `must be an integer between ${MIN_YEAR} and ${MAX_YEAR}` });
    return null;
  };

  const value: BookInput = {
    title: requiredString('title'),
    author: requiredString('author'),
    year: optionalYear('year'),
    isbn: input.isbn === undefined || input.isbn === null ? null : requiredString('isbn'),
  };

  return errors.length > 0 ? { ok: false, errors } : { ok: true, value };
}

/** Parses a path parameter as a book ID, or returns undefined if it can't be one. */
export function parseId(raw: string): number | undefined {
  if (!/^[1-9]\d*$/.test(raw)) return undefined;
  const id = Number(raw);
  return Number.isSafeInteger(id) ? id : undefined;
}
