import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { createApp } from "../src/app";
import { BookStore } from "../src/store";

describe("Book API", () => {
  let server: Server;
  let store: BookStore;
  let base: string;

  before(async () => {
    store = new BookStore(":memory:");
    server = createApp(store).listen(0);
    await new Promise<void>((resolve) => server.once("listening", resolve));
    base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });

  after(async () => {
    await new Promise<void>((resolve) => server.close(() => resolve()));
    store.close();
  });

  async function createBook(body: unknown): Promise<Response> {
    return fetch(`${base}/books`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
  }

  it("GET /health returns ok", async () => {
    const res = await fetch(`${base}/health`);
    assert.equal(res.status, 200);
    assert.deepEqual(await res.json(), { status: "ok" });
  });

  it("POST /books creates a book and returns 201", async () => {
    const res = await createBook({
      title: "Dune",
      author: "Frank Herbert",
      year: 1965,
      isbn: "9780441172719",
    });
    assert.equal(res.status, 201);
    const book = await res.json();
    assert.equal(book.title, "Dune");
    assert.equal(book.author, "Frank Herbert");
    assert.equal(book.year, 1965);
    assert.equal(book.isbn, "9780441172719");
    assert.ok(Number.isInteger(book.id) && book.id > 0);
  });

  it("POST /books without title or author returns 400", async () => {
    assert.equal((await createBook({ author: "Someone" })).status, 400);
    assert.equal((await createBook({ title: "Untitled" })).status, 400);
    assert.equal((await createBook({ title: "  ", author: "Someone" })).status, 400);
    assert.equal((await createBook({ title: "T", author: "A", year: "nineteen" })).status, 400);
  });

  it("GET /books lists books and filters by ?author= (case-insensitive)", async () => {
    await createBook({ title: "The Hobbit", author: "J.R.R. Tolkien", year: 1937 });
    await createBook({ title: "Dune Messiah", author: "Frank Herbert", year: 1969 });

    const all = await (await fetch(`${base}/books`)).json();
    assert.ok(Array.isArray(all) && all.length >= 3);

    const herbert = await (await fetch(`${base}/books?author=frank%20herbert`)).json();
    assert.ok(herbert.length >= 2);
    assert.ok(herbert.every((b: { author: string }) => /herbert/i.test(b.author)));

    const none = await (await fetch(`${base}/books?author=Nobody`)).json();
    assert.deepEqual(none, []);
  });

  it("GET /books/:id returns the book, 404 for unknown/non-numeric ids", async () => {
    const created = await (await createBook({ title: "Foundation", author: "Isaac Asimov" })).json();
    const res = await fetch(`${base}/books/${created.id}`);
    assert.equal(res.status, 200);
    assert.equal((await res.json()).title, "Foundation");

    assert.equal((await fetch(`${base}/books/999999`)).status, 404);
    assert.equal((await fetch(`${base}/books/abc`)).status, 404);
  });

  it("PUT /books/:id updates a book and validates input", async () => {
    const created = await (await createBook({ title: "Old Title", author: "Author One", year: 2000 })).json();

    const res = await fetch(`${base}/books/${created.id}`, {
      method: "PUT",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ title: "New Title", year: 2001 }),
    });
    assert.equal(res.status, 200);
    const updated = await res.json();
    assert.equal(updated.title, "New Title");
    assert.equal(updated.year, 2001);
    assert.equal(updated.author, "Author One"); // untouched field preserved

    const bad = await fetch(`${base}/books/${created.id}`, {
      method: "PUT",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ title: "" }),
    });
    assert.equal(bad.status, 400);

    const missing = await fetch(`${base}/books/999999`, {
      method: "PUT",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ title: "X" }),
    });
    assert.equal(missing.status, 404);
  });

  it("DELETE /books/:id deletes and subsequent GET returns 404", async () => {
    const created = await (await createBook({ title: "To Delete", author: "Ephemeral" })).json();
    const res = await fetch(`${base}/books/${created.id}`, { method: "DELETE" });
    assert.equal(res.status, 204);
    assert.equal((await fetch(`${base}/books/${created.id}`)).status, 404);
    assert.equal((await fetch(`${base}/books/${created.id}`, { method: "DELETE" })).status, 404);
  });

  it("malformed JSON returns 400 and unknown routes return 404 JSON", async () => {
    const res = await fetch(`${base}/books`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: "{not json",
    });
    assert.equal(res.status, 400);
    assert.equal((await fetch(`${base}/nope`)).status, 404);
  });
});
