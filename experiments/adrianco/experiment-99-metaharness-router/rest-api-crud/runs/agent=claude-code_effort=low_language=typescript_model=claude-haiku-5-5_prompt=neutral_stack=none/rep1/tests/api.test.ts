import { test, before, after, describe } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import type { Server } from "node:http";
import { createServer } from "node:http";
import { createRequestHandler } from "../src/app.js";
import { BookRepository } from "../src/db.js";
import { validateBook, parseId } from "../src/validation.js";

let server: Server;
let repo: BookRepository;
let base: string;

before(async () => {
  repo = new BookRepository(":memory:");
  server = createServer(createRequestHandler(repo));
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  base = `http://127.0.0.1:${port}`;
});

after(async () => {
  await new Promise<void>((resolve) => server.close(() => resolve()));
  repo.close();
});

const sample = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441013593" };

async function call(method: string, path: string, body?: unknown) {
  const res = await fetch(base + path, {
    method,
    headers: body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body),
  });
  const text = await res.text();
  return { status: res.status, body: text ? JSON.parse(text) : undefined };
}

describe("book API integration", () => {
  test("health check returns ok", async () => {
    const r = await call("GET", "/health");
    assert.equal(r.status, 200);
    assert.deepEqual(r.body, { status: "ok" });
  });

  test("create, get, update, and delete a book", async () => {
    const created = await call("POST", "/books", sample);
    assert.equal(created.status, 201);
    const id = created.body.id;
    assert.equal(created.body.title, "Dune");

    const fetched = await call("GET", `/books/${id}`);
    assert.equal(fetched.status, 200);
    assert.deepEqual(fetched.body, created.body);

    const updated = await call("PUT", `/books/${id}`, { ...sample, title: "Dune Messiah", year: 1969 });
    assert.equal(updated.status, 200);
    assert.equal(updated.body.title, "Dune Messiah");
    assert.equal(updated.body.year, 1969);

    const deleted = await call("DELETE", `/books/${id}`);
    assert.equal(deleted.status, 204);
    assert.equal((await call("GET", `/books/${id}`)).status, 404);
  });

  test("list filters by author", async () => {
    await call("POST", "/books", { title: "Emma", author: "Jane Austen" });
    await call("POST", "/books", { title: "Persuasion", author: "Jane Austen", year: 1817 });
    const all = await call("GET", "/books");
    assert.equal(all.status, 200);
    assert.ok(Array.isArray(all.body));
    const austen = await call("GET", "/books?author=" + encodeURIComponent("jane austen"));
    assert.equal(austen.status, 200);
    assert.ok(austen.body.length >= 2);
    assert.ok(austen.body.every((b: { author: string }) => b.author === "Jane Austen"));
  });

  test("create rejects missing title and author with 400", async () => {
    const r = await call("POST", "/books", { year: 2000 });
    assert.equal(r.status, 400);
    assert.equal(r.body.details.length, 2);
  });

  test("malformed JSON returns 400", async () => {
    const r = await call("POST", "/books", "{not json");
    assert.equal(r.status, 400);
  });

  test("unknown id returns 404 and invalid id returns 400", async () => {
    assert.equal((await call("GET", "/books/999999")).status, 404);
    assert.equal((await call("PUT", "/books/999999", sample)).status, 404);
    assert.equal((await call("DELETE", "/books/999999")).status, 404);
    assert.equal((await call("GET", "/books/abc")).status, 400);
  });

  test("unknown route returns 404 and wrong method returns 405", async () => {
    assert.equal((await call("GET", "/nope")).status, 404);
    assert.equal((await call("PATCH", "/books")).status, 405);
  });
});

describe("validation", () => {
  test("accepts minimal valid book and normalises fields", () => {
    const r = validateBook({ title: "  Hyperion ", author: "Dan Simmons" });
    assert.equal(r.ok, true);
    assert.deepEqual(r.value, { title: "Hyperion", author: "Dan Simmons", year: null, isbn: null });
  });

  test("rejects blank strings and bad year", () => {
    const r = validateBook({ title: "   ", author: "", year: 1.5 });
    assert.equal(r.ok, false);
    assert.equal(r.errors.length, 3);
  });

  test("parseId accepts only positive integers", () => {
    assert.equal(parseId("42"), 42);
    assert.equal(parseId("0"), null);
    assert.equal(parseId("1.5"), null);
    assert.equal(parseId("-1"), null);
  });
});
