import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';
import type { Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { createApp } from '../src/app';
import { BookStore, type Book } from '../src/store';

interface TestEnv {
  baseUrl: string;
  store: BookStore;
  close(): Promise<void>;
}

/**
 * Start the app against a fresh in-memory SQLite database on an ephemeral
 * port, so every test runs in complete isolation.
 */
async function startTestServer(): Promise<TestEnv> {
  const store = new BookStore(':memory:');
  const app = createApp(store);
  const server: Server = app.listen(0);
  await new Promise<void>((resolve) => {
    server.once('listening', resolve);
  });
  const address = server.address() as AddressInfo;
  const baseUrl = `http://127.0.0.1:${address.port}`;
  return {
    baseUrl,
    store,
    close: () =>
      new Promise<void>((resolve, reject) => {
        // Destroy keep-alive sockets so close() completes immediately.
        server.closeAllConnections();
        server.close((err) => {
          if (err) {
            reject(err);
            return;
          }
          store.close();
          resolve();
        });
      }),
  };
}

let env: TestEnv;

beforeEach(async () => {
  env = await startTestServer();
});

afterEach(async () => {
  await env.close();
});

interface RequestOptions {
  body?: unknown;
  rawBody?: string;
}

async function request(method: string, path: string, options: RequestOptions = {}): Promise<Response> {
  const headers: Record<string, string> = {};
  let body: string | undefined;
  if (options.rawBody !== undefined) {
    body = options.rawBody;
    headers['Content-Type'] = 'application/json';
  } else if (options.body !== undefined) {
    body = JSON.stringify(options.body);
    headers['Content-Type'] = 'application/json';
  }
  return fetch(`${env.baseUrl}${path}`, { method, headers, body });
}

async function createBook(overrides: Record<string, unknown> = {}): Promise<Book> {
  const res = await request('POST', '/books', {
    body: {
      title: 'Default Title',
      author: 'Default Author',
      year: 2000,
      isbn: '978-0000000000',
      ...overrides,
    },
  });
  assert.equal(res.status, 201);
  return (await res.json()) as Book;
}

// --- Health check ---------------------------------------------------------

test('GET /health responds 200 with status ok', async () => {
  const res = await request('GET', '/health');
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), { status: 'ok' });
});

// --- POST /books ----------------------------------------------------------

test('POST /books creates a book, returns 201, Location header, and persists it', async () => {
  const res = await request('POST', '/books', {
    body: {
      title: 'The Hobbit',
      author: 'J. R. R. Tolkien',
      year: 1937,
      isbn: '978-0547928227',
    },
  });
  assert.equal(res.status, 201);
  const created = (await res.json()) as Book;
  assert.ok(Number.isInteger(created.id) && created.id > 0);
  assert.equal(created.title, 'The Hobbit');
  assert.equal(created.author, 'J. R. R. Tolkien');
  assert.equal(created.year, 1937);
  assert.equal(created.isbn, '978-0547928227');
  assert.equal(res.headers.get('location'), `/books/${created.id}`);

  const fetched = await request('GET', `/books/${created.id}`);
  assert.equal(fetched.status, 200);
  assert.deepEqual(await fetched.json(), created);
});

test('POST /books accepts minimal input (title + author only)', async () => {
  const res = await request('POST', '/books', {
    body: { title: 'Snow Crash', author: 'Neal Stephenson' },
  });
  assert.equal(res.status, 201);
  const created = (await res.json()) as Book;
  assert.equal(created.year, null);
  assert.equal(created.isbn, null);
});

test('POST /books rejects a missing title with 400', async () => {
  const res = await request('POST', '/books', { body: { author: 'Someone' } });
  assert.equal(res.status, 400);
  const body = (await res.json()) as { errors: string[] };
  assert.ok(body.errors.some((e) => e.includes('title')));
});

test('POST /books rejects a missing or blank author with 400', async () => {
  const missing = await request('POST', '/books', { body: { title: 'X' } });
  assert.equal(missing.status, 400);
  const blank = await request('POST', '/books', { body: { title: 'X', author: '   ' } });
  assert.equal(blank.status, 400);
  for (const res of [missing, blank]) {
    const body = (await res.json()) as { errors: string[] };
    assert.ok(body.errors.some((e) => e.includes('author')));
  }
});

test('POST /books rejects a non-integer year with 400', async () => {
  const res = await request('POST', '/books', {
    body: { title: 'X', author: 'Y', year: 'nineteen-eighty-four' },
  });
  assert.equal(res.status, 400);
  const body = (await res.json()) as { errors: string[] };
  assert.ok(body.errors.some((e) => e.includes('year')));
});

test('POST /books rejects malformed JSON with 400', async () => {
  const res = await request('POST', '/books', { rawBody: '{not valid json' });
  assert.equal(res.status, 400);
  const body = (await res.json()) as { error: string };
  assert.match(body.error, /invalid json/i);
});

// --- GET /books -----------------------------------------------------------

test('GET /books returns an empty list initially', async () => {
  const res = await request('GET', '/books');
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), []);
});

test('GET /books lists all books ordered by id', async () => {
  const a = await createBook({ title: 'Book A', author: 'Author One' });
  const b = await createBook({ title: 'Book B', author: 'Author Two' });
  const res = await request('GET', '/books');
  assert.equal(res.status, 200);
  const books = (await res.json()) as Book[];
  assert.equal(books.length, 2);
  assert.deepEqual(
    books.map((x) => x.id),
    [a.id, b.id]
  );
});

test('GET /books supports the ?author= filter (case-insensitive substring)', async () => {
  await createBook({ title: 'Dune', author: 'Frank Herbert' });
  await createBook({ title: 'Neuromancer', author: 'William Gibson' });
  await createBook({ title: '2001: A Space Odyssey', author: 'Arthur C. Clarke' });

  const exact = (await request('GET', '/books?author=Frank Herbert')) as Response;
  assert.equal(exact.status, 200);
  let books = (await exact.json()) as Book[];
  assert.equal(books.length, 1);
  assert.equal(books[0]?.title, 'Dune');

  const caseInsensitive = await request('GET', '/books?author=GIBSON');
  books = (await caseInsensitive.json()) as Book[];
  assert.equal(books.length, 1);
  assert.equal(books[0]?.title, 'Neuromancer');

  const partial = await request('GET', '/books?author=her');
  books = (await partial.json()) as Book[];
  assert.equal(books.length, 1);

  const noMatch = await request('GET', '/books?author=nobody');
  assert.deepEqual(await noMatch.json(), []);

  const emptyFilter = await request('GET', '/books?author=');
  books = (await emptyFilter.json()) as Book[];
  assert.equal(books.length, 3);
});

// --- GET /books/:id -------------------------------------------------------

test('GET /books/:id returns 404 for an unknown id', async () => {
  const res = await request('GET', '/books/999');
  assert.equal(res.status, 404);
  assert.deepEqual(await res.json(), { error: 'Book not found' });
});

test('GET /books/:id returns 400 for a non-numeric id', async () => {
  const res = await request('GET', '/books/abc');
  assert.equal(res.status, 400);
});

// --- PUT /books/:id -------------------------------------------------------

test('PUT /books/:id replaces the book and keeps the same id', async () => {
  const original = await createBook({
    title: 'Old Title',
    author: 'Old Author',
    year: 1999,
    isbn: '111',
  });
  const res = await request('PUT', `/books/${original.id}`, {
    body: { title: 'New Title', author: 'New Author', year: 2024, isbn: '222' },
  });
  assert.equal(res.status, 200);
  const updated = (await res.json()) as Book;
  assert.equal(updated.id, original.id);
  assert.equal(updated.title, 'New Title');
  assert.equal(updated.author, 'New Author');
  assert.equal(updated.year, 2024);
  assert.equal(updated.isbn, '222');

  const fetched = await request('GET', `/books/${original.id}`);
  assert.deepEqual(await fetched.json(), updated);
});

test('PUT /books/:id clears year and isbn when omitted', async () => {
  const original = await createBook();
  const res = await request('PUT', `/books/${original.id}`, {
    body: { title: 'Only Title', author: 'Only Author' },
  });
  assert.equal(res.status, 200);
  const updated = (await res.json()) as Book;
  assert.equal(updated.year, null);
  assert.equal(updated.isbn, null);
});

test('PUT /books/:id requires title and author', async () => {
  const original = await createBook();
  const res = await request('PUT', `/books/${original.id}`, {
    body: { year: 2024 },
  });
  assert.equal(res.status, 400);
  const body = (await res.json()) as { errors: string[] };
  assert.ok(body.errors.some((e) => e.includes('title')));
  assert.ok(body.errors.some((e) => e.includes('author')));
});

test('PUT /books/:id returns 404 for an unknown id', async () => {
  const res = await request('PUT', '/books/999', {
    body: { title: 'X', author: 'Y' },
  });
  assert.equal(res.status, 404);
});

// --- DELETE /books/:id ----------------------------------------------------

test('DELETE /books/:id returns 204 and removes the book', async () => {
  const book = await createBook();
  const res = await request('DELETE', `/books/${book.id}`);
  assert.equal(res.status, 204);
  assert.equal(await res.text(), '');

  const fetched = await request('GET', `/books/${book.id}`);
  assert.equal(fetched.status, 404);

  const list = await request('GET', '/books');
  assert.deepEqual(await list.json(), []);
});

test('DELETE /books/:id returns 404 for an unknown id', async () => {
  const res = await request('DELETE', '/books/999');
  assert.equal(res.status, 404);
});

// --- Routing --------------------------------------------------------------

test('unknown routes return a JSON 404', async () => {
  const res = await request('GET', '/nope');
  assert.equal(res.status, 404);
  const body = (await res.json()) as { error: string };
  assert.ok(typeof body.error === 'string' && body.error.length > 0);
});