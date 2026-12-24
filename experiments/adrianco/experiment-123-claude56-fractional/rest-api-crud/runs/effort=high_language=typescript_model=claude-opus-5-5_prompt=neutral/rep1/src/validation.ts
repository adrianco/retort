import type { BookInput } from "./types.js";

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; errors: Record<string, string> };

const MAX_TITLE = 500;
const MAX_AUTHOR = 300;

/** Normalises an ISBN by stripping hyphens/spaces; returns null if format is invalid. */
export function normalizeIsbn(raw: string): string | null {
  const s = raw.replace(/[\s-]/g, "").toUpperCase();
  if (/^\d{9}[\dX]$/.test(s) || /^\d{13}$/.test(s)) return s;
  return null;
}

/**
 * Validates a request body for creating or replacing a book.
 * - title, author: required non-empty strings
 * - year: optional integer (null allowed), not in the future
 * - isbn: optional ISBN-10 or ISBN-13 string (hyphens/spaces allowed), null allowed
 */
export function validateBookInput(body: unknown): ValidationResult {
  const errors: Record<string, string> = {};

  if (body === null || typeof body !== "object" || Array.isArray(body)) {
    return { ok: false, errors: { body: "Request body must be a JSON object" } };
  }
  const b = body as Record<string, unknown>;

  let title = "";
  if (b.title === undefined || b.title === null) {
    errors.title = "title is required";
  } else if (typeof b.title !== "string") {
    errors.title = "title must be a string";
  } else if (b.title.trim() === "") {
    errors.title = "title must not be empty";
  } else if (b.title.trim().length > MAX_TITLE) {
    errors.title = `title must be at most ${MAX_TITLE} characters`;
  } else {
    title = b.title.trim();
  }

  let author = "";
  if (b.author === undefined || b.author === null) {
    errors.author = "author is required";
  } else if (typeof b.author !== "string") {
    errors.author = "author must be a string";
  } else if (b.author.trim() === "") {
    errors.author = "author must not be empty";
  } else if (b.author.trim().length > MAX_AUTHOR) {
    errors.author = `author must be at most ${MAX_AUTHOR} characters`;
  } else {
    author = b.author.trim();
  }

  let year: number | null = null;
  if (b.year !== undefined && b.year !== null) {
    const maxYear = new Date().getFullYear() + 1;
    if (typeof b.year !== "number" || !Number.isInteger(b.year)) {
      errors.year = "year must be an integer";
    } else if (b.year > maxYear) {
      errors.year = `year must not be later than ${maxYear}`;
    } else {
      year = b.year;
    }
  }

  let isbn: string | null = null;
  if (b.isbn !== undefined && b.isbn !== null) {
    if (typeof b.isbn !== "string") {
      errors.isbn = "isbn must be a string";
    } else {
      const normalized = normalizeIsbn(b.isbn);
      if (normalized === null) {
        errors.isbn = "isbn must be a valid ISBN-10 or ISBN-13";
      } else {
        isbn = normalized;
      }
    }
  }

  if (Object.keys(errors).length > 0) return { ok: false, errors };
  return { ok: true, value: { title, author, year, isbn } };
}

/** Parses a route id parameter; returns null when it is not a positive integer. */
export function parseId(raw: string): number | null {
  if (!/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return Number.isSafeInteger(n) && n > 0 ? n : null;
}
