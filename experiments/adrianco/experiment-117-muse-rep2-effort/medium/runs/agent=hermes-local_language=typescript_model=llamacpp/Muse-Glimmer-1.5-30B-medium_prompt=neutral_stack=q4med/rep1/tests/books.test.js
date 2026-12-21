const { test, before, after } = require("node:test");
const assert = require("node:assert/strict");
const { createApp } = require("../dist/app");
const { SqliteBookStore } = require("../dist/store");

let server;
let store;
let base;

before(async () => {
  store = new SqliteBookStore(":memory:");
  server = createApp(store).listen(0);
  await new Promise((resolve) => server.once("listening", resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});

after(async () => {
  await new Promise((resolve) => server.close(resolve));
  store.close();
});

async function req(method, path, body) {
  const res = await fetch(`${base}${path}`, {
    method,
    headers: body !== undefined ? { "Content-Type": "application/json" } : undefined,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}

test("GET /health returns ok", async () => {
  const { status, json } = await req("GET", "/health");
  assert.equal(status, 200);
  assert.deepEqual(json, { status: "ok" });
});

test("POST /books creates a book (201) and GET /books lists it", async () => {
  const created = await req("POST", "/books", {
    title: "Dune", author: "Frank Herbert", year: 1965, isbn: "978-0441172719",
  });
  assert.equal(created.status, 201);
  assert.equal(created.json.id, 1);
  assert.equal(created.json.title, "Dune");
  assert.equal(created.json.year, 1965);

  const list = await req("GET", "/books");
  assert.equal(list.status, 200);
  assert.equal(list.json.length, 1);
});

test("GET /books?author= filters case-insensitively", async () => {
  await req("POST", "/books", { title: "Pride and Prejudice", author: "Jane Austen", year: 1813 });
  const filtered = await req("GET", `/books?author=${encodeURIComponent("jane")}`);
  assert.equal(filtered.status, 200);
  assert.equal(filtered.json.length, 1);
  assert.equal(filtered.json[0].title, "Pride and Prejudice");

  const none = await req("GET", "/books?author=NoSuchAuthor");
  assert.deepEqual(none.json, []);
});

test("POST /books rejects missing title/author and bad year with 400", async () => {
  assert.equal((await req("POST", "/books", { author: "X" })).status, 400);
  assert.equal((await req("POST", "/books", { title: "  ", author: "X" })).status, 400);
  assert.equal((await req("POST", "/books", { title: "T", author: "A", year: "1965" })).status, 400);
  assert.equal((await req("POST", "/books", { title: "T" })).status, 400);
});

test("GET /books/:id returns the book, 404 for unknown id", async () => {
  const { json } = await req("GET", "/books/1");
  assert.equal(json.title, "Dune");
  assert.equal((await req("GET", "/books/9999")).status, 404);
  assert.equal((await req("GET", "/books/not-a-number")).status, 404);
});

test("PUT /books/:id updates a book and returns 404 for unknown id", async () => {
  const updated = await req("PUT", "/books/1", {
    title: "Dune Messiah", author: "Frank Herbert", year: 1969, isbn: "978-0441172696",
  });
  assert.equal(updated.status, 200);
  assert.equal(updated.json.title, "Dune Messiah");
  assert.equal(updated.json.year, 1969);
  assert.equal((await req("PUT", "/books/9999", { title: "X", author: "Y" })).status, 404);
  assert.equal((await req("PUT", "/books/1", { title: "" })).status, 400);
});

test("DELETE /books/:id removes the book (204) then 404", async () => {
  assert.equal((await req("DELETE", "/books/1")).status, 204);
  assert.equal((await req("GET", "/books/1")).status, 404);
  assert.equal((await req("DELETE", "/books/1")).status, 404);
});

test("persistence: store reads back rows written to a file-backed DB", async () => {
  const fs = require("node:fs");
  const os = require("node:os");
  const path = require("node:path");
  const file = path.join(os.tmpdir(), `book-api-test-${process.pid}.db`);
  fs.rmSync(file, { force: true });
  const s1 = new SqliteBookStore(file);
  s1.create({ title: "Persisted", author: "Test Author" });
  s1.close();
  const s2 = new SqliteBookStore(file);
  assert.equal(s2.list().length, 1);
  assert.equal(s2.list()[0].title, "Persisted");
  s2.close();
  fs.rmSync(file, { force: true });
});
