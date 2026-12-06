/**
 * Integration tests for the book collection HTTP API.
 *
 * The Express app is wired to a fresh in-memory BookStore and served on an
 * ephemeral loopback port; every test makes real HTTP requests against it.
 */
import { describe, it, before, after, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import type { AddressInfo } from 'node:net';
import type { Server } from 'node:http';
import { BookStore } from '../src/store';
import { createApp } from '../src/app';
import type { Book } from '../src/types';

let store: BookStore;
let server: Server;
let baseUrl: string;

async function request(
  method: string,
  path: string,
  body?: unknown,
): Promise<{ status: number; body: unknown }> {
  const headers: Record<string, string> = {};
  let payload: string | undefined;
  if (body !== undefined) {
    headers['content-type'] = 'application/json';
    payload = JSON.stringify(body);
  }
  const res = await fetch(`${baseUrl}${path}`, { method, headers, body: payload });
  const text = await res.text();
  let parsed: unknown;
  try {
    parsed = text.length > 0 ? JSON.parse(text) : undefined;
  } catch {
    parsed = text;
  }
  return { status: res.status, body: parsed };
}

before(async () => {
  store = new BookStore(':memory:');
  const app = createApp(store);
  server = app.listen(0);
  await new Promise<void>((resolve) => server.once('listening', () => resolve()));
  const address = server.address() as AddressInfo;
  baseUrl = `http://127.0.0.1:${address.port}`;
});

after(() => {
  server.close();
  store.close();
});

beforeEach(() => {
  store.deleteAll();
});

describe('GET /health', () => {
  it('returns 200 with an ok status', async () => {
    const res = await request('GET', '/health');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { status: 'ok' });
  });
});

describe('POST /books', () => {
  it('creates a book and returns it with 201', async () => {
    const res = await request('POST', '/books', {
      title: 'Dune',
      author: 'Frank Herbert',
      year: 1965,
      isbn: '978-0441013593',
    });
    assert.equal(res.status, 201);
    const book = res.body as Book;
    assert.equal(book.id, 1);
    assert.equal(book.title, 'Dune');
    assert.equal(book.author, 'Frank Herbert');
    assert.equal(book.year, 1965);
    assert.equal(book.isbn, '978-0441013593');
  });

  it('accepts a book without optional fields', async () => {
    const res = await request('POST', '/books', { title: 'Soup', author: 'RW' });
    assert.equal(res.status, 201);
    const book = res.body as Book;
    assert.equal(book.year, null);
    assert.equal(book.isbn, null);
  });

  it('rejects a missing title with 400', async () => {
    const res = await request('POST', '/books', { author: 'Some Author' });
    assert.equal(res.status, 400);
    assert.ok((res.body as { error: string }).error);
  });

  it('rejects a missing author with 400', async () => {
    const res = await request('POST', '/books', { title: 'Dune' });
    assert.equal(res.status, 400);
  });

  it('rejects an empty title with 400', async () => {
    const res = await request('POST', '/books', { title: '   ', author: 'A' });
    assert.equal(res.status, 400);
  });

  it('rejects a non-integer year with 400', async () => {
    const res = await request('POST', '/books', { title: 'Dune', author: 'A', year: 'not-a-year' });
    assert.equal(res.status, 400);
  });

  it('rejects a malformed JSON body with 400', async () => {
    const res = await fetch(`${baseUrl}/books`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{not valid json',
    });
    assert.equal(res.status, 400);
  });
});

describe('GET /books', () => {
  it('returns an empty array when there are no books', async () => {
    const res = await request('GET', '/books');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, []);
  });

  it('returns all books', async () => {
    await request('POST', '/books', { title: 'A', author: 'Author A' });
    await request('POST', '/books', { title: 'B', author: 'Author B' });
    const res = await request('GET', '/books');
    assert.equal(res.status, 200);
    const books = res.body as Book[];
    assert.ok(Array.isArray(books));
    assert.equal(books.length, 2);
  });

  it('filters by author exactly, case-insensitively', async () => {
    await request('POST', '/books', { title: 'Dune', author: 'Frank Herbert' });
    await request('POST', '/books', { title: 'Soup', author: 'Bovary' });
    const res = await request('GET', `/books?author=${encodeURIComponent('FRANK HERBERT')}`);
    assert.equal(res.status, 200);
    const books = res.body as Book[];
    assert.equal(books.length, 1);
    assert.equal(books[0]!.author, 'Frank Herbert');
  });

  it('returns an empty array when the filter matches nothing', async () => {
    await request('POST', '/books', { title: 'Dune', author: 'Frank Herbert' });
    const res = await request('GET', '/books?author=NoSuchAuthor');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, []);
  });
});

describe('GET /books/:id', () => {
  it('returns the book when it exists', async () => {
    const created = await request('POST', '/books', { title: 'Dune', author: 'Frank Herbert' });
    const id = (created.body as Book).id;
    const res = await request('GET', `/books/${id}`);
    assert.equal(res.status, 200);
    assert.equal((res.body as Book).title, 'Dune');
  });

  it('returns 404 for a missing book', async () => {
    const res = await request('GET', '/books/999999');
    assert.equal(res.status, 404);
    assert.ok((res.body as { error: string }).error);
  });

  it('returns 400 for a non-numeric id', async () {
    const res = await request('GET', '/books/not-a-number');
    assert.equal(res.status, 400);
  });
});

describe('PUT /books/:id', () => {
  it('updates the book and returns it', async () => {
    const created = await request('POST', '/books', {
      title: 'Dune',
      author: 'Frank Herbert',
      year: 1965,
    });
    const id = (created.body as Book).id;
    const res = await request('PUT', `/books/${id}`, { title: 'Dune (revise)', year: 1970 });
    assert.equal(res.status, 200);
    const book = res.body as Book;
    assert.equal(book.id, id);
    assert.equal(book.title, 'Dune (revise)');
    assert.equal(book.year, 1970);
    // the author was not included in the update, so it is preserved
    assert.equal(book.author, 'Frank Herbert');
  });

  it('returns 404 for a missing book', async () => {
    const res = await request('PUT', '/books/999999', { title: 'x' });
    assert.equal(res.status, 404);
  });

  it('returns 400 for a non-numeric id', async () => {
    const res = await request('PUT', '/books/abc', { title: 'x' });
    assert.equal(res.status, 400);
  });

  it('clears a field when null is provided', async () => {
    const created = await request('POST', '/books', {
      title: 'Dune',
      author: 'Frank Herbert',
      year: 1965,
      isbn: '123',
    });
    const id = (created.body as Book).id;
    const res = await request('PUT', `/books/${id}`, { isbn: null });
    assert.equal(res.status, 200);
    assert.equal((res.body as Book).isbn, null);
  });
});

describe('DELETE /books/:id', () => {
  it('removes the book and returns it', async () => {
    const created = await request('POST', '/books', { title: 'Dune', author: 'Frank Herbert' });
    const id = (created.body as Book).id;
    const res = await request('DELETE', `/books/${id}`);
    assert.equal(res.status, 200);
    assert.equal((res.body as Book).id, id);
    // no longer retrievable
    const after = await request('GET', `/books/${id}`);
    assert.equal(after.status, 404);
  });

  it('returns 404 for a missing book', async () => {
    const res = await request('DELETE', '/books/999999');
    assert.equal(res.status, 404);
  });

  it('returns 400 for a non-numeric id', async () => {
    const res = await request('DELETE', '/books/abc');
    assert.equal(res.status, 400);
  });
});

describe('unknown routes', () => {
  it('returns 404 JSON for an unknown path', async () => {
    const res = await request('GET', '/nope');
    assert.equal(res.status, 404);
    assert.ok((res.body as { error: string }).error);
  });
});