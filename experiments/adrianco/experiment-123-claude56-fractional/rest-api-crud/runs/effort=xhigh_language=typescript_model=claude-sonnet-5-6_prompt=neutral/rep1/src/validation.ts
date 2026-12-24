import type { BookInput } from "./repository.js";

export interface FieldError {
  field: string;
  message: string;
}

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; errors: FieldError[] };

export const MAX_TEXT_LENGTH = 500;
export const MAX_ISBN_LENGTH = 32;
export const MIN_YEAR = -9999; // negative years allow for ancient works
export const MAX_YEAR = 9999;

/**
 * Validates and normalises a request body. `title` and `author` are required;
 * `year` and `isbn` are optional and default to null. Unknown fields are ignored.
 */
export function validateBook(body: unknown): ValidationResult {
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return {
      ok: false,
      errors: [{ field: "body", message: "request body must be a JSON object" }],
    };
  }

  const input = body as Record<string, unknown>;
  const errors: FieldError[] = [];

  function text(field: string, maxLength: number, required: boolean): string | null {
    const value = input[field];
    if (value === undefined || value === null) {
      if (required) errors.push({ field, message: `${field} is required` });
      return null;
    }
    if (typeof value !== "string") {
      errors.push({ field, message: `${field} must be a string` });
      return null;
    }
    const trimmed = value.trim();
    if (trimmed === "") {
      errors.push({ field, message: `${field} must not be blank` });
    } else if (trimmed.length > maxLength) {
      errors.push({ field, message: `${field} must be at most ${maxLength} characters` });
    }
    return trimmed;
  }

  const title = text("title", MAX_TEXT_LENGTH, true);
  const author = text("author", MAX_TEXT_LENGTH, true);
  const isbn = text("isbn", MAX_ISBN_LENGTH, false);

  const year = input.year ?? null;
  if (
    year !== null &&
    !(typeof year === "number" && Number.isInteger(year) && year >= MIN_YEAR && year <= MAX_YEAR)
  ) {
    errors.push({
      field: "year",
      message: `year must be an integer between ${MIN_YEAR} and ${MAX_YEAR}`,
    });
  }

  if (errors.length > 0) return { ok: false, errors };

  return {
    ok: true,
    value: { title: title!, author: author!, year: year as number | null, isbn },
  };
}
