import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { MAX_ISBN_LENGTH, MAX_TEXT_LENGTH, validateBook } from "../src/validation.js";

const valid = { title: "Dune", author: "Frank Herbert" };

/** Names of the fields rejected for a given body. */
function rejected(body: unknown): string[] {
  const result = validateBook(body);
  return result.ok ? [] : result.errors.map((e) => e.field);
}

describe("validateBook", () => {
  it("trims text and drops unknown fields", () => {
    const result = validateBook({
      title: "  Dune ",
      author: " Frank Herbert ",
      isbn: " 123 ",
      id: 99,
    });
    assert.deepEqual(result, {
      ok: true,
      value: { title: "Dune", author: "Frank Herbert", year: null, isbn: "123" },
    });
  });

  it("accepts explicit nulls for optional fields", () => {
    assert.equal(validateBook({ ...valid, year: null, isbn: null }).ok, true);
  });

  it("requires a non-blank string title and author", () => {
    for (const value of [undefined, null, "", "   ", 5, {}, []]) {
      assert.deepEqual(rejected({ ...valid, title: value }), ["title"], `title: ${value}`);
      assert.deepEqual(rejected({ ...valid, author: value }), ["author"], `author: ${value}`);
    }
  });

  it("rejects years that are not integers in range", () => {
    for (const year of ["1965", 1965.5, true, 10_000, -10_000, Infinity]) {
      assert.deepEqual(rejected({ ...valid, year }), ["year"], `year: ${year}`);
    }
    assert.deepEqual(rejected({ ...valid, year: -700 }), []);
  });

  it("rejects a blank or non-string isbn", () => {
    for (const isbn of ["", "  ", 9780441013593]) {
      assert.deepEqual(rejected({ ...valid, isbn }), ["isbn"], `isbn: ${isbn}`);
    }
  });

  it("enforces length limits", () => {
    assert.deepEqual(rejected({ ...valid, title: "x".repeat(MAX_TEXT_LENGTH) }), []);
    assert.deepEqual(rejected({ ...valid, title: "x".repeat(MAX_TEXT_LENGTH + 1) }), ["title"]);
    assert.deepEqual(rejected({ ...valid, isbn: "1".repeat(MAX_ISBN_LENGTH + 1) }), ["isbn"]);
  });

  it("rejects bodies that are not JSON objects", () => {
    for (const body of [undefined, null, "text", 1, [valid]]) {
      assert.deepEqual(rejected(body), ["body"]);
    }
  });
});
