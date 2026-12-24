import assert from "node:assert/strict";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { afterEach, beforeEach, test } from "node:test";
import { createApp } from "../src/app.js";
import { createStore, type Store } from "../src/db.js";

let store: Store;
let server: Server;
let base: string;

beforeEach(async () => {
  store = createStore(":memory:");
  server = createApp(store).listen(0);
  await new Promise((resolve) => server.once("listening", resolve));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

afterEach(async () => {
  await new Promise((resolve) => server.close(resolve));
  store.close();
});

const send = (method: string, path: string, body?: unknown) =>
  fetch(base + path, {
    method,
    headers: { "content-type": "application/json" },
    body: typeof body === "string" ? body : JSON.stringify(body),
  });

const dune = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441013593" };

test("health check", async () => {
  const res = await send("GET", "/health");
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), { status: "ok" });
});

test("create, get, update and delete a book", async () => {
  const created = await send("POST", "/books", dune);
  assert.equal(created.status, 201);
  assert.equal(created.headers.get("location"), "/books/1");
  assert.deepEqual(await created.json(), { id: 1, ...dune });

  assert.deepEqual(await (await send("GET", "/books/1")).json(), { id: 1, ...dune });

  const updated = await send("PUT", "/books/1", { title: "Dune Messiah", author: "Frank Herbert" });
  assert.equal(updated.status, 200);
  assert.deepEqual(await updated.json(), {
    id: 1, title: "Dune Messiah", author: "Frank Herbert", year: null, isbn: null,
  });

  assert.equal((await send("DELETE", "/books/1")).status, 204);
  assert.equal((await send("GET", "/books/1")).status, 404);
});

test("list books with author filter", async () => {
  await send("POST", "/books", dune);
  await send("POST", "/books", { title: "Emma", author: "Jane Austen" });

  const all = (await (await send("GET", "/books")).json()) as unknown[];
  assert.equal(all.length, 2);

  const filtered = await send("GET", "/books?author=Jane%20Austen");
  assert.deepEqual(await filtered.json(), [
    { id: 2, title: "Emma", author: "Jane Austen", year: null, isbn: null },
  ]);
  assert.deepEqual(await (await send("GET", "/books?author=Nobody")).json(), []);
});

test("rejects invalid input", async () => {
  for (const body of [{}, { title: " ", author: "A" }, { title: "T" },
    { ...dune, year: "1965" }, { ...dune, isbn: 1 }, [], "{bad json"]) {
    assert.equal((await send("POST", "/books", body)).status, 400, JSON.stringify(body));
  }
  assert.deepEqual(await (await send("GET", "/books")).json(), []);

  await send("POST", "/books", dune);
  assert.equal((await send("PUT", "/books/1", { title: "Only title" })).status, 400);
  assert.deepEqual(await (await send("GET", "/books/1")).json(), { id: 1, ...dune });
});

test("unknown or malformed IDs return 404", async () => {
  for (const id of ["999", "abc", "1.5", "-1", "0"]) {
    assert.equal((await send("GET", `/books/${id}`)).status, 404, id);
    assert.equal((await send("PUT", `/books/${id}`, dune)).status, 404, id);
    assert.equal((await send("DELETE", `/books/${id}`)).status, 404, id);
  }
});
