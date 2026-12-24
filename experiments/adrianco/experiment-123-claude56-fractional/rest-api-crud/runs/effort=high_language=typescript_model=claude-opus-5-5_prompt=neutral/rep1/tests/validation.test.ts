import { describe, expect, it } from "vitest";
import { normalizeIsbn, parseId, validateBookInput } from "../src/validation.js";

describe("validateBookInput", () => {
  it("accepts a full valid book and trims/normalises fields", () => {
    const r = validateBookInput({
      title: "  Dune ",
      author: " Frank Herbert ",
      year: 1965,
      isbn: "978-0-441-17271-9",
    });
    expect(r).toEqual({
      ok: true,
      value: { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441172719" },
    });
  });

  it("accepts a book with only title and author", () => {
    const r = validateBookInput({ title: "T", author: "A" });
    expect(r).toEqual({ ok: true, value: { title: "T", author: "A", year: null, isbn: null } });
  });

  it("requires title and author", () => {
    const r = validateBookInput({});
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.errors.title).toMatch(/required/);
      expect(r.errors.author).toMatch(/required/);
    }
  });

  it("rejects blank and non-string title/author", () => {
    const r = validateBookInput({ title: "   ", author: 42 });
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.errors.title).toMatch(/empty/);
      expect(r.errors.author).toMatch(/string/);
    }
  });

  it("rejects invalid year and isbn", () => {
    const r = validateBookInput({ title: "T", author: "A", year: 19.5, isbn: "abc" });
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.errors.year).toBeDefined();
      expect(r.errors.isbn).toBeDefined();
    }
    const future = validateBookInput({ title: "T", author: "A", year: 99999 });
    expect(future.ok).toBe(false);
    const str = validateBookInput({ title: "T", author: "A", year: "1999" });
    expect(str.ok).toBe(false);
  });

  it("rejects non-object bodies", () => {
    expect(validateBookInput(null).ok).toBe(false);
    expect(validateBookInput([]).ok).toBe(false);
    expect(validateBookInput("x").ok).toBe(false);
  });
});

describe("normalizeIsbn", () => {
  it("handles ISBN-10 and ISBN-13 forms", () => {
    expect(normalizeIsbn("0-306-40615-2")).toBe("0306406152");
    expect(normalizeIsbn("080442957x")).toBe("080442957X");
    expect(normalizeIsbn("978 3 16 148410 0")).toBe("9783161484100");
    expect(normalizeIsbn("12345")).toBeNull();
  });
});

describe("parseId", () => {
  it("accepts positive integers only", () => {
    expect(parseId("1")).toBe(1);
    expect(parseId("42")).toBe(42);
    expect(parseId("0")).toBeNull();
    expect(parseId("-1")).toBeNull();
    expect(parseId("1.5")).toBeNull();
    expect(parseId("abc")).toBeNull();
    expect(parseId("99999999999999999999")).toBeNull();
  });
});
