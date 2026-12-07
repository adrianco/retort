import { after, before, describe, it } from "node:test";
import assert from "node:assert/strict";
import type { Server } from "node:http";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createApp } from "../src/app.ts";
import { BookStore } from "../src/db.ts";

interface ApiResponse {
  status: number;
  data: unknown;
  location: string | null;
}

describe("Book API (HTTP integration)", () => {
  let store: BookStore;
  let server: Server;
  let baseUrl: string;

  before(async () => {
    store = new BookStore(":memory:");
    const app = createApp(store);
    server = app.listen(0);
    await new Promise<void>((resolve) => server.once("listening", resolve));
    const address = server.address();
    const port = typeof address === "object" && address !== null ? address.port : 0;
    baseUrl = `http://127.0.0.1:${port}`;
  });

  after(async () => {
    await new Promise<void>((resolve) => server.close(() => resolve()));
    store.close();
  });

  async function request(
    method: string,
    path: string,
    body?: unknown,
    rawBody?: string,
  ): Promise<ApiResponse> {
    const headers: Record<string, string> = {};
    let payload: string | undefined;
    if (rawBody !== undefined) {
      headers["content-type"] = "application/json";
      payload = rawBody;
    } else if (body !== undefined) {
      headers["content-type"] = "application/json";
      payload = JSON.stringify(body);
    }
    const res = await fetch(baseUrl + path, { method, headers, body: payload });
    const text = await res.text();
    return {
      status: res.status,
      data: text.length > 0 ? JSON.parse(text) : undefined,
      location: res.headers.get("location"),
    };
  }

  describe("GET /health", () => {
    it("returns 200 with status ok", async () => {
      const res = await request("GET", "/health");
      assert.equal(res.status, 200);
      assert.deepEqual(res.data, { status: "ok" });
    });
  });

  describe("POST /books", () => {
    it("creates a book and returns 201 with id and Location header", async () => {
      const res = await request("POST", "/books", {
        title: "The Hobbit",
        author: "J.R.R. Tolkien",
        year: 1937,
        isbn: "978-0261103283",
      });
      assert.equal(res.status, 201);
      assert.equal(res.location, `/books/${(res.data as { id: number }).id}`);
      const book = res.data as Record<string, unknown>;
      assert.equal(typeof book["id"], "number");
      assert.equal(book["title"], "The Hobbit");
      assert.equal(book["author"], "J.R.R. Tolkien");
      assert.equal(book["year"], 1937);
      assert.equal(book["isbn"], "978-0261103283");
    });

    it("creates a book with only required fields (year/isbn null)", async () => {
      const res = await request("POST", "/books", { title: "Minimal", author: "Someone" });
      assert.equal(res.status, 201);
      const book = res.data as Record<string, unknown>;
      assert.equal(book["year"], null);
      assert.equal(book["isbn"], null);
    });

    it("rejects a missing title with 400", async () => {
      const res = await request("POST", "/books", { author: "Someone" });
      assert.equal(res.status, 400);
      const body = res.data as { error: string; details: Array<{ field: string }> };
      assert.equal(body.error, "validation failed");
      assert.ok(body.details.some((d) => d.field === "title"));
    });

    it("rejects a missing author with 400", async () => {
      const res = await request("POST", "/books", { title: "No Author" });
      assert.equal(res.status, 400);
      const body = res.data as { details: Array<{ field: string }> };
      assert.ok(body.details.some((d) => d.field === "author"));
    });

    it("rejects blank title/author strings with 400", async () => {
      const res = await request("POST", "/books", { title: "   ", author: "" });
      assert.equal(res.status, 400);
    });

    it("rejects a non-integer year with 400", async () => {
      const res = await request("POST", "/books", { title: "T", author: "A", year: 1999.5 });
      assert.equal(res.status, 400);
      const body = res.data as { details: Array<{ field: string }> };
      assert.ok(body.details.some((d) => d.field === "year"));
    });

    it("rejects malformed JSON with 400", async () => {
      const res = await request("POST", "/books", undefined, "{not json");
      assert.equal(res.status, 400);
      assert.deepEqual(res.data, { error: "malformed JSON body" });
    });

    it("rejects a non-object body with 400", async () => {
      const res = await request("POST", "/books", [1, 2, 3]);
      assert.equal(res.status, 400);
    });
  });

  describe("GET /books", () => {
    it("lists all books", async () => {
      await request("POST", "/books", { title: "Listed A", author: "List Author One" });
      await request("POST", "/books", { title: "Listed B", author: "List Author Two" });
      const res = await request("GET", "/books");
      assert.equal(res.status, 200);
      const books = res.data as Array<Record<string, unknown>>;
      assert.ok(Array.isArray(books));
      assert.ok(books.length >= 2);
      assert.ok(books.some((b) => b["title"] === "Listed A"));
      assert.ok(books.some((b) => b["title"] === "Listed B"));
    });

    it("filters by author case-insensitively", async () => {
      await request("POST", "/books", { title: "Silmarillion", author: "J.R.R. Tolkien" });
      await request("POST", "/books", { title: "A Wizard of Earthsea", author: "Ursula K. Le Guin" });
      const res = await request("GET", "/books?author=tolkien");
      assert.equal(res.status, 200);
      const books = res.data as Array<Record<string, unknown>>;
      assert.ok(books.length >= 1);
      assert.ok(books.every((b) => String(b["author"]).toLowerCase().includes("tolkien")));
    });

    it("returns an empty list when the author filter matches nothing", async () => {
      const res = await request("GET", "/books?author=NoSuchPerson");
      assert.equal(res.status, 200);
      assert.deepEqual(res.data, []);
    });
  });

  describe("GET /books/:id", () => {
    it("returns the book with 200", async () => {
      const created = await request("POST", "/books", { title: "Get Me", author: "Getter" });
      const id = (created.data as { id: number }).id;
      const res = await request("GET", `/books/${id}`);
      assert.equal(res.status, 200);
      assert.deepEqual(res.data, created.data);
    });

    it("returns 404 for an unknown id", async () => {
      const res = await request("GET", "/books/999999");
      assert.equal(res.status, 404);
      assert.deepEqual(res.data, { error: "book not found" });
    });

    it("returns 400 for a malformed id", async () => {
      const res = await request("GET", "/books/abc");
      assert.equal(res.status, 400);
    });
  });

  describe("PUT /books/:id", () => {
    it("updates a book and returns 200", async () => {
      const created = await request("POST", "/books", {
        title: "Old Title",
        author: "Old Author",
        year: 1900,
      });
      const id = (created.data as { id: number }).id;
      const res = await request("PUT", `/books/${id}`, {
        title: "New Title",
        author: "New Author",
        year: 2024,
        isbn: "111-222333444",
      });
      assert.equal(res.status, 200);
      assert.deepEqual(res.data, {
        id,
        title: "New Title",
        author: "New Author",
        year: 2024,
        isbn: "111-222333444",
      });
      const fetched = await request("GET", `/books/${id}`);
      assert.deepEqual(fetched.data, res.data);
    });

    it("returns 404 when updating an unknown id", async () => {
      const res = await request("PUT", "/books/999999", { title: "T", author: "A" });
      assert.equal(res.status, 404);
    });

    it("returns 400 when the payload fails validation", async () => {
      const created = await request("POST", "/books", { title: "T", author: "A" });
      const id = (created.data as { id: number }).id;
      const res = await request("PUT", `/books/${id}`, { author: "Only Author" });
      assert.equal(res.status, 400);
    });
  });

  describe("DELETE /books/:id", () => {
    it("deletes a book with 204 and it is gone afterwards", async () => {
      const created = await request("POST", "/books", { title: "Delete Me", author: "Gone" });
      const id = (created.data as { id: number }).id;
      const del = await request("DELETE", `/books/${id}`);
      assert.equal(del.status, 204);
      const fetched = await request("GET", `/books/${id}`);
      assert.equal(fetched.status, 404);
    });

    it("returns 404 when deleting an unknown id", async () => {
      const res = await request("DELETE", "/books/999999");
      assert.equal(res.status, 404);
    });
  });

  describe("routing", () => {
    it("returns JSON 404 for unknown routes", async () => {
      const res = await request("GET", "/nope");
      assert.equal(res.status, 404);
      assert.deepEqual(res.data, { error: "not found" });
    });
  });
});

describe("BookStore (unit)", () => {
  it("persists books to a SQLite file across reopen", () => {
    const dir = mkdtempSync(join(tmpdir(), "bookstore-"));
    const file = join(dir, "books.db");
    try {
      let store = new BookStore(file);
      const created = store.create({ title: "Dune", author: "Frank Herbert", year: 1965, isbn: null });
      assert.equal(created.id, 1);
      store.close();

      store = new BookStore(file);
      const fetched = store.get(1);
      assert.deepEqual(fetched, { id: 1, title: "Dune", author: "Frank Herbert", year: 1965, isbn: null });
      assert.equal(store.list().length, 1);
      store.close();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("filters authors case-insensitively and escapes LIKE wildcards", () => {
    const store = new BookStore(":memory:");
    try {
      store.create({ title: "X", author: "100% Real Author", year: null, isbn: null });
      store.create({ title: "Y", author: "Normal Author", year: null, isbn: null });
      const hits = store.list("100%");
      assert.equal(hits.length, 1);
      assert.equal(hits[0]?.title, "X");
      // "%" and "_" are matched literally (escaped), not as LIKE wildcards:
      // only the author actually containing "%" matches, and "_" matches nobody.
      assert.equal(store.list("%").length, 1);
      assert.equal(store.list("_").length, 0);
    } finally {
      store.close();
    }
  });

  it("returns undefined for update/delete of a missing id", () => {
    const store = new BookStore(":memory:");
    try {
      assert.equal(store.update(42, { title: "T", author: "A", year: null, isbn: null }), undefined);
      assert.equal(store.delete(42), false);
    } finally {
      store.close();
    }
  });
});