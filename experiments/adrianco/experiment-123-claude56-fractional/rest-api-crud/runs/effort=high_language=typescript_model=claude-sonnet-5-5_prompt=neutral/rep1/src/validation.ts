import type { BookInput } from "./db.js";

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; errors: string[] };

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/**
 * Validate a book payload. `base` supplies existing values for partial updates
 * (fields absent from the body fall back to base).
 */
export function validateBook(body: unknown, base?: Partial<BookInput>): ValidationResult {
  if (!isObject(body)) return { ok: false, errors: ["Request body must be a JSON object"] };
  const errors: string[] = [];
  const pick = (k: keyof BookInput) => (k in body ? body[k] : base?.[k]);

  const title = pick("title");
  const author = pick("author");
  const year = pick("year");
  const isbn = pick("isbn");

  if (typeof title !== "string" || title.trim() === "") errors.push("title is required and must be a non-empty string");
  if (typeof author !== "string" || author.trim() === "") errors.push("author is required and must be a non-empty string");

  if (year !== undefined && year !== null) {
    if (typeof year !== "number" || !Number.isInteger(year) || year < -5000 || year > 9999) {
      errors.push("year must be an integer");
    }
  }
  if (isbn !== undefined && isbn !== null) {
    if (typeof isbn !== "string" || !/^[0-9Xx\- ]{10,17}$/.test(isbn)) {
      errors.push("isbn must be a string of 10-17 digits, hyphens or spaces");
    }
  }
  if (errors.length) return { ok: false, errors };

  return {
    ok: true,
    value: {
      title: (title as string).trim(),
      author: (author as string).trim(),
      year: (year as number | null | undefined) ?? null,
      isbn: (isbn as string | null | undefined) ?? null,
    },
  };
}
