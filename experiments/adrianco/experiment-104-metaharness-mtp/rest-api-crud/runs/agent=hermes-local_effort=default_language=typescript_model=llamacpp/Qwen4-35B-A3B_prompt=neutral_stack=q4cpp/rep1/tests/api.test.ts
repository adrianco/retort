import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';
import type { Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { createApp } from '../src/app';
import { BookStore } from '../src/store';

let server: Server;
let store: BookStore;
let baseUrl: string;

interface ApiResult {
  status: number;
  body: unknown;
  headers: Headers;
}

/** Start a fresh server + in-memory store for each test (full isolation). */
beforeEach(async () => {
  store = new BookStore(':memory:');
  const app = createApp(store);
  server = app.listen(0);
  await new Promise<void>((resolve) => server.once('listening', () => resolve()));
  const address = server.address() as AddressInfo;
  baseUrl = `http://127.0.0.1:${address.port}`;
});

afterEach(async () => {
  server.closeAllConnections();
  await new Promise<void>((resolve) => server.close(() => resolve()));
  store.close();
});

async function api(
  method: string,
  path: string,
  body?: unknown,
  rawBody?: string,
): Promise<ApiResult> {
  const res = await fetch(baseUrl + path, {
    method,
    headers: body !== undefined || rawBody !== undefined
      ? { 'Content-Type': 'application/json' }
      : undefined,
    body: rawBody ?? (body !== undefined ? JSON.stringify(body) : undefined),
  });
  const text = await res.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = text;
    }
  }
  return { status: res.status, body: parsed, headers: res.headers };
}

function sampleBook(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    title: 'The Hobbit',
    author: 'J.R.R. Tolkien',
    year: 1937,
    isbn: '978-0261103283',
    ...overrides,
  };
}

// --- Health check ----------------------------------------------------------

test('GET /health returns 200 with ok status', async () => {
  const res = await api('GET', '/health');
  assert.equal(res.status, 200);
  assert.deepEqual(res.body, { status: 'ok' });
});

// --- POST /books -----------------------------------------------------------

test('POST /books creates a book, returns 201 with Location header', async () => {
  const res = await api('POST', '/books', sampleBook());
  assert.equal(res.status, 201);
  assert.match(res.headers.get('location') ?? '', /^\/books\/\d+$/);
  const body = res.body as Record<string, unknown>;
  assert.equal(typeof body.id, 'number');
  assert.equal(body.title, 'The Hobbit');
  assert.equal(body.author, 'J.R.R. Tolkien');
  assert.equal(body.year, 1937);
  assert.equal(body.isbn, '978-0261103283');
});

test('POST /books accepts title and author only (optional fields omitted)', async () => {
  const res = await api('POST', '/books', { title: 'Minimal', author: 'Someone' });
  assert.equal(res.status, 201);
  const body = res.body as Record<string, unknown>;
  assert.equal(body.year, null);
  assert.equal(body.isbn, null);
});

test('POST /books rejects a missing title with 400', async () => {
  const res = await api('POST', '/books', { author: 'Someone' });
  assert.equal(res.status, 400);
  assert.match((res.body as Record<string, unknown>).error as string, /title/i);
});

test('POST /books rejects a missing author with 400', async () => {
  const res = await api('POST', '/books', { title: 'Something' });
  assert.equal(res.status, 400);
  assert.match((res.body as Record<string, unknown>).error as string, /author/i);
});

test('POST /books rejects empty-string title and author with 400', async () => {
  const res1 = await api('POST', '/books', { title: '   ', author: 'Someone' });
  assert.equal(res1.status, 400);
  const res2 = await api('POST', '/books', { title: 'Something', author: '' });
  assert.equal(res2.status, 400);
});

test('POST /books rejects wrong-typed fields with 400', async () => {
  const resTitle = await api('POST', '/books', { title: 42, author: 'Someone' });
  assert.equal(resTitle.status, 400);
  const resYear = await api('POST', '/books', { title: 'T', author: 'A', year: '1937' });
  assert.equal(resYear.status, 400);
  const resIsbn = await api('POST', '/books', { title: 'T', author: 'A', isbn: 123 });
  assert.equal(resIsbn.status, 400);
});

test('POST /books rejects a malformed JSON body with 400', async () => {
  const res = await api('POST', '/books', undefined, '{not valid json');
  assert.equal(res.status, 400);
  assert.ok((res.body as Record<string, unknown>).error);
});

test('POST /books works without an explicit Content-Type header', async () => {
  // Some simple clients (curl -d, requests data=...) omit it; the body is
  // still parsed as JSON.
  const res = await fetch(baseUrl + '/books', {
    method: 'POST',
    body: JSON.stringify(sampleBook()),
  });
  assert.equal(res.status, 201);
});

// --- GET /books ------------------------------------------------------------

test('GET /books returns all books as a JSON array', async () => {
  await api('POST', '/books', sampleBook({ title: 'First' }));
  await api('POST', '/books', sampleBook({ title: 'Second' }));
  const res = await api('GET', '/books');
  assert.equal(res.status, 200);
  assert.ok(Array.isArray(res.body));
  const books = res.body as Array<Record<string, unknown>>;
  assert.equal(books.length, 2);
  assert.deepEqual(
    books.map((b) => b.title),
    ['First', 'Second'],
  );
});

test('GET /books returns an empty array when there are no books', async () => {
  const res = await api('GET', '/books');
  assert.equal(res.status, 200);
  assert.deepEqual(res.body, []);
});

test('GET /books?author= filters by author (case-insensitive)', async () => {
  await api('POST', '/books', sampleBook({ title: 'The Hobbit', author: 'J.R.R. Tolkien' }));
  await api('POST', '/books', sampleBook({ title: 'Neuromancer', author: 'William Gibson' }));
  await api('POST', '/books', sampleBook({ title: 'Pattern Recognition', author: 'William Gibson' }));

  const tolkien = await api('GET', '/books?author=tolkien');
  assert.equal(tolkien.status, 200);
  const tolkienBooks = tolkien.body as Array<Record<string, unknown>>;
  assert.equal(tolkienBooks.length, 1);
  assert.equal(tolkienBooks[0].title, 'The Hobbit');

  const gibson = await api('GET', '/books?author=GIBSON');
  assert.equal((gibson.body as unknown[]).length, 2);

  const nobody = await api('GET', '/books?author=nobody');
  assert.deepEqual(nobody.body, []);
});

// --- GET /books/:id --------------------------------------------------------

test('GET /books/:id returns the book', async () => {
  const created = await api('POST', '/books', sampleBook());
  const id = (created.body as Record<string, unknown>).id as number;
  const res = await api('GET', `/books/${id}`);
  assert.equal(res.status, 200);
  assert.deepEqual(res.body, created.body);
});

test('GET /books/:id returns 404 for an unknown id', async () => {
  const res = await api('GET', '/books/999999');
  assert.equal(res.status, 404);
  assert.ok((res.body as Record<string, unknown>).error);
});

test('GET /books/:id returns 400 for a non-numeric id', async () => {
  const res = await api('GET', '/books/abc');
  assert.equal(res.status, 400);
});

// --- PUT /books/:id --------------------------------------------------------

test('PUT /books/:id updates the book and keeps the id', async () => {
  const created = await api('POST', '/books', sampleBook());
  const id = (created.body as Record<string, unknown>).id as number;

  const res = await api('PUT', `/books/${id}`, {
    title: 'The Hobbit, Illustrated',
    author: 'J.R.R. Tolkien',
    year: 1966,
    isbn: '978-0345339645',
  });
  assert.equal(res.status, 200);
  const body = res.body as Record<string, unknown>;
  assert.equal(body.id, id);
  assert.equal(body.title, 'The Hobbit, Illustrated');
  assert.equal(body.year, 1966);
  assert.equal(body.isbn, '978-0345339645');

  const fetched = await api('GET', `/books/${id}`);
  assert.deepEqual(fetched.body, body);
});

test('PUT /books/:id rejects a missing title with 400 and leaves the book unchanged', async () => {
  const created = await api('POST', '/books', sampleBook());
  const id = (created.body as Record<string, unknown>).id as number;

  const res = await api('PUT', `/books/${id}`, { author: 'Someone Else' });
  assert.equal(res.status, 400);

  const fetched = await api('GET', `/books/${id}`);
  assert.equal((fetched.body as Record<string, unknown>).title, 'The Hobbit');
});

test('PUT /books/:id returns 404 for an unknown id', async () => {
  const res = await api('PUT', '/books/999999', sampleBook());
  assert.equal(res.status, 404);
});

// --- DELETE /books/:id -----------------------------------------------------

test('DELETE /books/:id removes the book and returns 204', async () => {
  const created = await api('POST', '/books', sampleBook());
  const id = (created.body as Record<string, unknown>).id as number;

  const res = await api('DELETE', `/books/${id}`);
  assert.equal(res.status, 204);

  const fetched = await api('GET', `/books/${id}`);
  assert.equal(fetched.status, 404);
  assert.deepEqual((await api('GET', '/books')).body, []);
});

test('DELETE /books/:id returns 404 for an unknown id', async () => {
  const res = await api('DELETE', '/books/999999');
  assert.equal(res.status, 404);
});

// --- Misc ------------------------------------------------------------------

test('unknown routes return a JSON 404', async () => {
  const res = await api('GET', '/nope');
  assert.equal(res.status, 404);
  assert.ok((res.body as Record<string, unknown>).error);
});

test('full lifecycle: create, list, update, delete via HTTP', async () => {
  const created = await api('POST', '/books', sampleBook());
  assert.equal(created.status, 201);
  const id = (created.body as Record<string, unknown>).id as number;

  assert.equal((await api('GET', '/books')).status, 200);
  assert.equal((await api('GET', `/books/${id}`)).status, 200);
  assert.equal((await api('PUT', `/books/${id}`, sampleBook({ year: 1938 }))).status, 200);
  assert.equal((await api('DELETE', `/books/${id}`)).status, 204);
  assert.equal((await api('GET', `/books/${id}`)).status, 404);
});
