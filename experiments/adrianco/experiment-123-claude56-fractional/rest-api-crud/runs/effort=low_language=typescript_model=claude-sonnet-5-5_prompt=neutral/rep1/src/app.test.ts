import { test } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { createApp } from "./app.js";

async function withServer(fn: (u: string) => Promise<void>) {
  const s = createApp().listen(0);
  try { await fn(`http://127.0.0.1:${(s.address() as AddressInfo).port}`); } finally { s.close(); }
}
const j = (body: unknown, method = "POST") => ({ method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

test("health", () => withServer(async (u) => {
  const r = await fetch(u + "/health");
  assert.equal(r.status, 200);
  assert.deepEqual(await r.json(), { status: "ok" });
}));

test("create, get, update, delete", () => withServer(async (u) => {
  const c = await fetch(u + "/books", j({ title: "Dune", author: "Herbert", year: 1965, isbn: "123" }));
  assert.equal(c.status, 201);
  const book: any = await c.json();
  assert.equal(book.title, "Dune");
  assert.equal((await fetch(`${u}/books/${book.id}`)).status, 200);
  const up = await fetch(`${u}/books/${book.id}`, j({ title: "Dune 2", author: "Herbert" }, "PUT"));
  assert.equal(((await up.json()) as any).title, "Dune 2");
  assert.equal((await fetch(`${u}/books/${book.id}`, { method: "DELETE" })).status, 204);
  assert.equal((await fetch(`${u}/books/${book.id}`)).status, 404);
}));

test("validation", () => withServer(async (u) => {
  assert.equal((await fetch(u + "/books", j({ author: "x" }))).status, 400);
  assert.equal((await fetch(u + "/books", j({ title: "x" }))).status, 400);
  assert.equal((await fetch(u + "/books", j({ title: "x", author: "y", year: "no" }))).status, 400);
}));

test("author filter", () => withServer(async (u) => {
  await fetch(u + "/books", j({ title: "A", author: "X" }));
  await fetch(u + "/books", j({ title: "B", author: "Y" }));
  const l: any[] = await (await fetch(u + "/books?author=X")).json() as any;
  assert.equal(l.length, 1);
  assert.equal(l[0].title, "A");
  assert.equal(((await (await fetch(u + "/books")).json()) as any[]).length, 2);
}));

test("404 on missing book", () => withServer(async (u) => {
  assert.equal((await fetch(u + "/books/999")).status, 404);
  assert.equal((await fetch(u + "/books/999", j({ title: "a", author: "b" }, "PUT"))).status, 404);
}));
