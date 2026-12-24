import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { createApp, validate } from "../src/app.js";

const server = createApp();
let base = "";
before(() => new Promise<void>(r => server.listen(0, () => { base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`; r(); })));
after(() => new Promise<void>(r => server.close(() => r())));
const req = (path: string, method = "GET", body?: unknown) =>
  fetch(base + path, { method, headers: { "Content-Type": "application/json" }, body: body === undefined ? undefined : JSON.stringify(body) });

test("health", async () => {
  const r = await req("/health");
  assert.equal(r.status, 200);
  assert.deepEqual(await r.json(), { status: "ok" });
});

test("validate requires title and author", () => {
  assert.deepEqual(validate({}), ["title is required", "author is required"]);
  assert.deepEqual(validate({ title: "a", author: "b", year: 1999 }), []);
  assert.ok(validate({ title: "a", author: "b", year: "x" }).length);
});

test("POST rejects invalid input", async () => {
  assert.equal((await req("/books", "POST", { author: "x" })).status, 400);
  const r = await fetch(base + "/books", { method: "POST", body: "{bad" });
  assert.equal(r.status, 400);
});

test("full CRUD lifecycle and author filter", async () => {
  let r = await req("/books", "POST", { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "123" });
  assert.equal(r.status, 201);
  const book = await r.json();
  assert.equal(book.title, "Dune");
  await req("/books", "POST", { title: "Emma", author: "Jane Austen" });

  r = await req("/books?author=frank%20herbert");
  const filtered = await r.json();
  assert.equal(filtered.length, 1);
  assert.equal((await (await req("/books")).json()).length, 2);

  r = await req(`/books/${book.id}`);
  assert.equal(r.status, 200);

  r = await req(`/books/${book.id}`, "PUT", { title: "Dune Messiah", author: "Frank Herbert", year: 1969 });
  assert.equal(r.status, 200);
  assert.equal((await r.json()).title, "Dune Messiah");

  assert.equal((await req(`/books/${book.id}`, "DELETE")).status, 204);
  assert.equal((await req(`/books/${book.id}`)).status, 404);
  assert.equal((await req(`/books/${book.id}`, "PUT", { title: "a", author: "b" })).status, 404);
  assert.equal((await req("/books/abc")).status, 400);
});
