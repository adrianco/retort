import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, it } from "node:test";
import { createApp } from "../src/app.js";
import { BookRepository } from "../src/repository.js";

const dune = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441013593" };
const emma = { title: "Emma", author: "Jane Austen", year: 1815, isbn: "9780141439587" };

describe("Book API", () => {
  let books: BookRepository;
  let server: Server;
  let baseUrl: string;

  beforeEach(async () => {
    books = new BookRepository(":memory:");
    server = createApp(books).listen(0, "127.0.0.1");
    await once(server, "listening");
    baseUrl = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });

  afterEach(async () => {
    const closed = once(server, "close");
    server.close();
    server.closeAllConnections();
    await closed;
    try {
      books.close();
    } catch {
      // already closed by the test
    }
  });

  /** Sends a request; strings are sent verbatim, anything else as JSON. */
  async function request(
    method: string,
    path: string,
    body?: unknown,
    contentType = "application/json",
  ) {
    const response = await fetch(baseUrl + path, {
      method,
      ...(body !== undefined && {
        headers: { "Content-Type": contentType },
        body: typeof body === "string" ? body : JSON.stringify(body),
      }),
    });
    const text = await response.text();
    return {
      status: response.status,
      headers: response.headers,
      body: text ? JSON.parse(text) : undefined,
    };
  }

  describe("GET /health", () => {
    it("reports ok", async () => {
      const res = await request("GET", "/health");
      assert.equal(res.status, 200);
      assert.deepEqual(res.body, { status: "ok" });
    });

    it("reports 503 when the database is unusable", async (t) => {
      t.mock.method(console, "error", () => {});
      books.close();
      const res = await request("GET", "/health");
      assert.equal(res.status, 503);
      assert.deepEqual(res.body, { status: "unavailable" });
    });
  });

  describe("POST /books", () => {
    it("creates a book that can then be fetched", async () => {
      const created = await request("POST", "/books", dune);
      assert.equal(created.status, 201);
      assert.deepEqual(created.body, { id: 1, ...dune });
      assert.equal(created.headers.get("location"), "/books/1");
      assert.match(created.headers.get("content-type")!, /application\/json/);

      const fetched = await request("GET", "/books/1");
      assert.equal(fetched.status, 200);
      assert.deepEqual(fetched.body, created.body);
    });

    it("defaults year and isbn to null", async () => {
      const res = await request("POST", "/books", { title: "Beowulf", author: "Unknown" });
      assert.equal(res.status, 201);
      assert.equal(res.body.year, null);
      assert.equal(res.body.isbn, null);
    });

    it("rejects a missing title and author, and stores nothing", async () => {
      const res = await request("POST", "/books", { year: 2000 });
      assert.equal(res.status, 400);
      assert.equal(res.body.error, "Validation failed");
      assert.deepEqual(
        res.body.details.map((d: { field: string }) => d.field),
        ["title", "author"],
      );
      assert.deepEqual((await request("GET", "/books")).body, []);
    });

    it("rejects malformed JSON", async () => {
      const res = await request("POST", "/books", "{not json");
      assert.equal(res.status, 400);
      assert.deepEqual(res.body, { error: "Malformed JSON" });
    });

    it("rejects a non-JSON content type", async () => {
      const res = await request("POST", "/books", "title=Dune", "application/x-www-form-urlencoded");
      assert.equal(res.status, 415);
    });

    it("rejects a request with no body", async () => {
      const res = await request("POST", "/books");
      assert.ok(res.status === 400 || res.status === 415, `unexpected status ${res.status}`);
      assert.equal(typeof res.body.error, "string");
    });

    it("rejects an oversized body", async () => {
      const res = await request("POST", "/books", { ...dune, notes: "x".repeat(200_000) });
      assert.equal(res.status, 413);
      assert.equal(typeof res.body.error, "string");
    });

    it("treats SQL metacharacters as plain text", async () => {
      const title = "Robert'); DROP TABLE books;--";
      const res = await request("POST", "/books", { title, author: "Bobby" });
      assert.equal(res.status, 201);
      assert.equal((await request("GET", "/books/1")).body.title, title);
    });
  });

  describe("GET /books", () => {
    it("lists all books in creation order", async () => {
      await request("POST", "/books", dune);
      await request("POST", "/books", emma);
      const res = await request("GET", "/books");
      assert.equal(res.status, 200);
      assert.deepEqual(res.body, [
        { id: 1, ...dune },
        { id: 2, ...emma },
      ]);
    });

    it("filters by author, ignoring case", async () => {
      await request("POST", "/books", dune);
      await request("POST", "/books", emma);
      const res = await request("GET", "/books?author=jane%20AUSTEN");
      assert.equal(res.status, 200);
      assert.deepEqual(res.body, [{ id: 2, ...emma }]);
    });

    it("ignores case in non-ASCII author names", async () => {
      await request("POST", "/books", { title: "Germinal", author: "Émile Zola" });
      const res = await request("GET", `/books?author=${encodeURIComponent("émile zola")}`);
      assert.equal(res.body.length, 1);
    });

    it("returns an empty list for an unknown author", async () => {
      await request("POST", "/books", dune);
      const res = await request("GET", "/books?author=Nobody");
      assert.equal(res.status, 200);
      assert.deepEqual(res.body, []);
    });

    it("treats a blank filter as no filter", async () => {
      await request("POST", "/books", dune);
      assert.equal((await request("GET", "/books?author=")).body.length, 1);
    });

    it("rejects a repeated author filter", async () => {
      const res = await request("GET", "/books?author=a&author=b");
      assert.equal(res.status, 400);
    });
  });

  describe("PUT /books/:id", () => {
    it("replaces a book, clearing omitted optional fields", async () => {
      await request("POST", "/books", dune);
      const update = { title: "Dune Messiah", author: "Frank Herbert", year: 1969 };
      const res = await request("PUT", "/books/1", update);
      assert.equal(res.status, 200);
      assert.deepEqual(res.body, { id: 1, ...update, isbn: null });
      assert.deepEqual((await request("GET", "/books/1")).body, res.body);
    });

    it("keeps the author filter in step with a changed author", async () => {
      await request("POST", "/books", dune);
      await request("PUT", "/books/1", emma);
      assert.deepEqual((await request("GET", "/books?author=Frank%20Herbert")).body, []);
      assert.equal((await request("GET", "/books?author=Jane%20Austen")).body.length, 1);
    });

    it("rejects invalid input without changing the book", async () => {
      await request("POST", "/books", dune);
      const res = await request("PUT", "/books/1", { title: "", author: "Frank Herbert" });
      assert.equal(res.status, 400);
      assert.equal((await request("GET", "/books/1")).body.title, "Dune");
    });

    it("returns 404 for a missing book rather than creating it", async () => {
      const res = await request("PUT", "/books/42", dune);
      assert.equal(res.status, 404);
      assert.deepEqual((await request("GET", "/books")).body, []);
    });
  });

  describe("DELETE /books/:id", () => {
    it("removes only the requested book", async () => {
      await request("POST", "/books", dune);
      await request("POST", "/books", emma);
      const res = await request("DELETE", "/books/1");
      assert.equal(res.status, 204);
      assert.equal(res.body, undefined);
      assert.equal((await request("GET", "/books/1")).status, 404);
      assert.deepEqual((await request("GET", "/books")).body, [{ id: 2, ...emma }]);
    });

    it("returns 404 when already deleted", async () => {
      await request("POST", "/books", dune);
      await request("DELETE", "/books/1");
      assert.equal((await request("DELETE", "/books/1")).status, 404);
    });

    it("does not reuse the ID of a deleted book", async () => {
      await request("POST", "/books", dune);
      await request("DELETE", "/books/1");
      assert.equal((await request("POST", "/books", emma)).body.id, 2);
    });
  });

  describe("errors", () => {
    it("returns 400 for malformed IDs", async () => {
      for (const id of ["abc", "0", "-1", "1.5", "1e3", "99999999999999999999", "%E0%A4%A"]) {
        for (const method of ["GET", "DELETE"]) {
          const res = await request(method, `/books/${id}`);
          assert.equal(res.status, 400, `${method} /books/${id}`);
          assert.equal(typeof res.body.error, "string");
        }
        assert.equal((await request("PUT", `/books/${id}`, dune)).status, 400, `PUT ${id}`);
      }
    });

    it("returns a JSON 404 for unknown routes", async () => {
      const res = await request("GET", "/nope");
      assert.equal(res.status, 404);
      assert.deepEqual(res.body, { error: "Not found" });
    });

    it("returns a JSON 500 without leaking details", async (t) => {
      t.mock.method(console, "error", () => {});
      books.close();
      const res = await request("GET", "/books");
      assert.equal(res.status, 500);
      assert.deepEqual(res.body, { error: "Internal server error" });
    });
  });
});

describe("persistence", () => {
  it("keeps books after the database is reopened", (t) => {
    const dir = mkdtempSync(join(tmpdir(), "books-test-"));
    t.after(() => rmSync(dir, { recursive: true, force: true }));
    const path = join(dir, "books.db");

    const first = new BookRepository(path);
    const created = first.create(dune);
    first.close();

    const second = new BookRepository(path);
    assert.deepEqual(second.get(created.id), created);
    second.close();
  });
});
