import { test, before, after, beforeEach } from 'node:test';
import * as assert from 'node:assert/strict';
import * as os from 'node:os';
import * as path from 'node:path';
import * as fs from 'node:fs';
import type { Server } from 'node:http';
import type { AddressInfo } from 'node:net';

import { createApp } from '../src/app';
import { useDatabase, closeDatabase, resetDatabase } from '../src/db';

let server: Server;
let baseUrl: string;
let tmpDir: string;

before(async () => {
  tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'book-api-test-'));
  useDatabase(path.join(tmpDir, 'test-books.db'));
  const app = createApp();
  await new Promise<void>((resolve) => {
    server = app.listen(0, () => resolve());
  });
  const addr = server.address() as AddressInfo;
  baseUrl = `http://127.0.0.1:${addr.port}`;
});

after(async () => {
  await new Promise<void>((resolve) => server.close(() => resolve()));
  closeDatabase();
  fs.rmSync(tmpDir, { recursive: true, force: true });
});

beforeEach(() => {
  resetDatabase();
});

async function req(
  method: string,
  path: string,
  body?: unknown
): Promise<{ status: number; json: any }> {
  const res = await fetch(`${baseUrl}${path}`, {
    method,
    headers: body !== undefined ? { 'Content-Type': 'application/json' } : undefined,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  let json: any = undefined;
  if (res.status !== 204) {
    json = await res.json();
  }
  return { status: res.status, json };
}

test('GET /health returns 200 with ok status', async () => {
  const { status, json } = await req('GET', '/health');
  assert.equal(status, 200);
  assert.deepEqual(json, { status: 'ok' });
});

test('POST /books creates a book and returns 201', async () => {
  const { status, json } = await req('POST', '/books', {
    title: 'The Hobbit',
    author: 'J.R.R. Tolkien',
    year: 1937,
    isbn: '978-0547928227',
  });
  assert.equal(status, 201);
  assert.equal(json.id, 1);
  assert.equal(json.title, 'The Hobbit');
  assert.equal(json.author, 'J.R.R. Tolkien');
  assert.equal(json.year, 1937);
  assert.equal(json.isbn, '978-0547928227');
});

test('POST /books without title or author returns 400', async () => {
  const { status, json } = await req('POST', '/books', { year: 2000 });
  assert.equal(status, 400);
  const fields = json.errors.map((e: any) => e.field).sort();
  assert.deepEqual(fields, ['author', 'title']);
});

test('POST /books with empty author returns 400', async () => {
  const { status } = await req('POST', '/books', { title: 'X', author: '   ' });
  assert.equal(status, 400);
});

test('GET /books lists all books', async () => {
  await req('POST', '/books', { title: 'Book A', author: 'Alice', year: 2001, isbn: '111' });
  await req('POST', '/books', { title: 'Book B', author: 'Bob', year: 2002, isbn: '222' });
  const { status, json } = await req('GET', '/books');
  assert.equal(status, 200);
  assert.equal(json.length, 2);
  assert.equal(json[0].title, 'Book A');
  assert.equal(json[1].title, 'Book B');
});

test('GET /books?author= filters by author (case-insensitive substring)', async () => {
  await req('POST', '/books', { title: 'Book A', author: 'Alice Smith', year: 2001, isbn: '111' });
  await req('POST', '/books', { title: 'Book B', author: 'Bob Jones', year: 2002, isbn: '222' });
  await req('POST', '/books', { title: 'Book C', author: 'Alice Jones', year: 2003, isbn: '333' });

  const { status, json } = await req('GET', '/books?author=alice');
  assert.equal(status, 200);
  assert.equal(json.length, 2);
  assert.ok(json.every((b: any) => b.author.toLowerCase().includes('alice')));

  const { json: jones } = await req('GET', '/books?author=jones');
  assert.equal(jones.length, 2);

  const { json: none } = await req('GET', '/books?author=nobody');
  assert.deepEqual(none, []);
});

test('GET /books/:id returns a single book', async () => {
  const created = await req('POST', '/books', { title: 'Solo', author: 'Author X', year: 1999, isbn: '999' });
  const { status, json } = await req('GET', `/books/${created.json.id}`);
  assert.equal(status, 200);
  assert.equal(json.title, 'Solo');
});

test('GET /books/:id returns 404 for missing book', async () => {
  const { status, json } = await req('GET', '/books/9999');
  assert.equal(status, 404);
  assert.equal(json.error, 'book not found');
});

test('PUT /books/:id updates a book', async () => {
  const created = await req('POST', '/books', { title: 'Old Title', author: 'Old Author', year: 1990, isbn: '000' });
  const id = created.json.id;

  const { status, json } = await req('PUT', `/books/${id}`, {
    title: 'New Title',
    year: 2020,
  });
  assert.equal(status, 200);
  assert.equal(json.title, 'New Title');
  assert.equal(json.year, 2020);
  assert.equal(json.author, 'Old Author'); // untouched
  assert.equal(json.isbn, '000'); // untouched
});

test('PUT /books/:id can clear optional fields with null', async () => {
  const created = await req('POST', '/books', { title: 'T', author: 'A', year: 2000, isbn: '123' });
  const { json } = await req('PUT', `/books/${created.json.id}`, { year: null, isbn: null });
  assert.equal(json.year, null);
  assert.equal(json.isbn, null);
});

test('PUT /books/:id returns 404 for missing book', async () => {
  const { status } = await req('PUT', '/books/9999', { title: 'X' });
  assert.equal(status, 404);
});

test('PUT /books/:id rejects empty title update', async () => {
  const created = await req('POST', '/books', { title: 'T', author: 'A', year: 2000, isbn: '123' });
  const { status } = await req('PUT', `/books/${created.json.id}`, { title: '  ' });
  assert.equal(status, 400);
});

test('DELETE /books/:id removes the book and returns 204', async () => {
  const created = await req('POST', '/books', { title: 'Doomed', author: 'Author Y', year: 1980, isbn: '888' });
  const id = created.json.id;

  const del = await req('DELETE', `/books/${id}`);
  assert.equal(del.status, 204);

  const { status } = await req('GET', `/books/${id}`);
  assert.equal(status, 404);
});

test('DELETE /books/:id returns 404 for missing book', async () => {
  const { status } = await req('DELETE', '/books/9999');
  assert.equal(status, 404);
});

test('malformed JSON body returns 400', async () => {
  const res = await fetch(`${baseUrl}/books`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: '{not valid json',
  });
  assert.equal(res.status, 400);
});

test('data persists across requests (SQLite backing store)', async () => {
  await req('POST', '/books', { title: 'Persisted', author: 'Persistent Author', year: 2024, isbn: '777' });
  const { json } = await req('GET', '/books?author=persistent');
  assert.equal(json.length, 1);
  assert.equal(json[0].title, 'Persisted');
});
