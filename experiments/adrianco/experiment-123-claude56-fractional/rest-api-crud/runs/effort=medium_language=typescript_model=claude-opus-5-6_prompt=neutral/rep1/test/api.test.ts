import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, it } from "node:test";
import { createApp } from "../src/app.js";
import { BookStore } from "../src/store.js";

const dune = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441013593" };
const emma = { title: "Emma", author: "Jane Austen", year: 1815, isbn: "9780141439587" };

let store: BookStore;
let server: Server;
let base: string;

beforeEach(async () => {
  store = new BookStore(":memory:");
  await new Promise<void>((resolve) => {
    server = createApp(store).listen(0, "127.0.0.1", () => resolve());
  });
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

afterEach(async () => {
  server.closeAllConnections();
  await new Promise((resolve) => server.close(resolve));
  store.close();
});

async function call(method: string, path: string, body?: unknown) {
  const res = await fetch(base + path, {
    method,
    headers: { "content-type": "application/json" },
    // Strings are sent verbatim so tests can send malformed JSON.
    body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body),
  });
  const text = await res.text();
  return { status: res.status, headers: res.headers, body: text ? JSON.parse(text) : undefined };
}

describe("GET /health", () => {
  it("reports ok", async () => {
    const res = await call("GET", "/health");
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { status: "ok" });
  });
});

describe("POST /books", () => {
  it("creates a book that can then be fetched", async () => {
    const res = await call("POST", "/books", dune);
    assert.equal(res.status, 201);
    assert.deepEqual(res.body, { id: 1, ...dune });
    assert.equal(res.headers.get("location"), "/books/1");
    assert.deepEqual((await call("GET", "/books/1")).body, res.body);
  });

  it("treats year and isbn as optional", async () => {
    const res = await call("POST", "/books", { title: "Dune", author: "Frank Herbert" });
    assert.equal(res.status, 201);
    assert.deepEqual(res.body, { id: 1, title: "Dune", author: "Frank Herbert", year: null, isbn: null });
  });

  it("reports every missing required field", async () => {
    const res = await call("POST", "/books", { year: 1965 });
    assert.equal(res.status, 400);
    assert.deepEqual(res.body.details, ["title is required", "author is required"]);
  });

  const invalid: [string, unknown][] = [
    ["blank title", { ...dune, title: "  " }],
    ["non-string author", { ...dune, author: 42 }],
    ["non-integer year", { ...dune, year: 1965.5 }],
    ["string year", { ...dune, year: "1965" }],
    ["non-string isbn", { ...dune, isbn: 9780441013593 }],
    ["array body", [dune]],
    ["missing body", undefined],
    ["malformed JSON", "{not json"],
  ];
  for (const [name, body] of invalid) {
    it(`rejects ${name}`, async () => {
      const res = await call("POST", "/books", body);
      assert.equal(res.status, 400);
      assert.equal(typeof res.body.error, "string");
      assert.deepEqual(store.list(), []);
    });
  }
});

describe("GET /books", () => {
  it("lists all books", async () => {
    assert.deepEqual((await call("GET", "/books")).body, []);
    store.create(dune);
    store.create(emma);
    const res = await call("GET", "/books");
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, [{ id: 1, ...dune }, { id: 2, ...emma }]);
  });

  it("filters by author, ignoring case", async () => {
    store.create(dune);
    store.create(emma);
    assert.deepEqual((await call("GET", "/books?author=jane%20austen")).body, [{ id: 2, ...emma }]);
    assert.deepEqual((await call("GET", "/books?author=Nobody")).body, []);
  });

  it("treats the author filter as data, not SQL", async () => {
    store.create(dune);
    const res = await call("GET", `/books?author=${encodeURIComponent("' OR 1=1 --")}`);
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, []);
  });
});

describe("PUT /books/:id", () => {
  it("replaces the book", async () => {
    store.create(dune);
    const res = await call("PUT", "/books/1", { title: "Dune Messiah", author: "Frank Herbert" });
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { id: 1, title: "Dune Messiah", author: "Frank Herbert", year: null, isbn: null });
    assert.deepEqual(store.get(1), res.body);
  });

  it("rejects invalid input and leaves the book unchanged", async () => {
    store.create(dune);
    assert.equal((await call("PUT", "/books/1", { title: "Only a title" })).status, 400);
    assert.deepEqual(store.get(1), { id: 1, ...dune });
  });
});

describe("DELETE /books/:id", () => {
  it("removes the book", async () => {
    store.create(dune);
    const res = await call("DELETE", "/books/1");
    assert.equal(res.status, 204);
    assert.equal(res.body, undefined);
    assert.equal((await call("GET", "/books/1")).status, 404);
  });
});

describe("errors", () => {
  for (const method of ["GET", "PUT", "DELETE"]) {
    const body = method === "PUT" ? dune : undefined;
    it(`${method} returns 404 for an unknown id and 400 for an invalid one`, async () => {
      const missing = await call(method, "/books/999", body);
      assert.equal(missing.status, 404);
      assert.deepEqual(missing.body, { error: "Book not found" });
      assert.equal((await call(method, "/books/abc", body)).status, 400);
    });
  }

  it("returns JSON for unknown routes", async () => {
    const res = await call("GET", "/nope");
    assert.equal(res.status, 404);
    assert.deepEqual(res.body, { error: "Route not found" });
  });
});

describe("BookStore", () => {
  it("persists books across reopening the database file", () => {
    const dir = mkdtempSync(join(tmpdir(), "books-"));
    try {
      const path = join(dir, "books.db");
      const first = new BookStore(path);
      first.create(dune);
      first.close();
      const second = new BookStore(path);
      assert.deepEqual(second.list(), [{ id: 1, ...dune }]);
      second.close();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
