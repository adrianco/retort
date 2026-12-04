export interface BookInput {
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

export interface ValidationResult {
  ok: boolean;
  errors: string[];
  value?: BookInput;
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** Validates a request body for create/update. title and author are required. */
export function validateBook(body: unknown): ValidationResult {
  if (!isPlainObject(body)) {
    return { ok: false, errors: ["request body must be a JSON object"] };
  }
  const errors: string[] = [];

  const title = body.title;
  if (typeof title !== "string" || title.trim() === "") {
    errors.push("title is required and must be a non-empty string");
  }

  const author = body.author;
  if (typeof author !== "string" || author.trim() === "") {
    errors.push("author is required and must be a non-empty string");
  }

  let year: number | null = null;
  if (body.year !== undefined && body.year !== null) {
    if (
      typeof body.year !== "number" ||
      !Number.isInteger(body.year) ||
      body.year < 0 ||
      body.year > 9999
    ) {
      errors.push("year must be an integer between 0 and 9999");
    } else {
      year = body.year;
    }
  }

  let isbn: string | null = null;
  if (body.isbn !== undefined && body.isbn !== null) {
    if (typeof body.isbn !== "string") {
      errors.push("isbn must be a string");
    } else {
      isbn = body.isbn.trim() === "" ? null : body.isbn.trim();
    }
  }

  if (errors.length > 0) return { ok: false, errors };
  return {
    ok: true,
    errors: [],
    value: {
      title: (title as string).trim(),
      author: (author as string).trim(),
      year,
      isbn,
    },
  };
}

/** Parses a path id segment into a positive integer, or null if invalid. */
export function parseId(raw: string): number | null {
  if (!/^[1-9]\d*$/.test(raw)) return null;
  const n = Number(raw);
  return Number.isSafeInteger(n) ? n : null;
}
