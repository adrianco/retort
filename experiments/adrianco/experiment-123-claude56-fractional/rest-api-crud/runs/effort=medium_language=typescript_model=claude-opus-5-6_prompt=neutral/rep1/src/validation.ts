import type { BookInput } from "./store.js";

export type ValidationResult =
  | { ok: true; value: BookInput }
  | { ok: false; details: string[] };

/** Validates a full book representation, as used by both POST and PUT. */
export function validateBook(body: unknown): ValidationResult {
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return { ok: false, details: ["request body must be a JSON object"] };
  }
  const { title, author, year, isbn } = body as Record<string, unknown>;
  const details: string[] = [];

  for (const [name, value] of Object.entries({ title, author })) {
    if (value === undefined || value === null) details.push(`${name} is required`);
    else if (typeof value !== "string") details.push(`${name} must be a string`);
    else if (value.trim() === "") details.push(`${name} must not be empty`);
  }
  if (year !== undefined && year !== null && !Number.isSafeInteger(year)) {
    details.push("year must be an integer");
  }
  if (isbn !== undefined && isbn !== null && (typeof isbn !== "string" || isbn.trim() === "")) {
    details.push("isbn must be a non-empty string");
  }
  if (details.length > 0) return { ok: false, details };

  return {
    ok: true,
    value: {
      title: (title as string).trim(),
      author: (author as string).trim(),
      year: (year as number | null | undefined) ?? null,
      isbn: (isbn as string | null | undefined)?.trim() ?? null,
    },
  };
}
