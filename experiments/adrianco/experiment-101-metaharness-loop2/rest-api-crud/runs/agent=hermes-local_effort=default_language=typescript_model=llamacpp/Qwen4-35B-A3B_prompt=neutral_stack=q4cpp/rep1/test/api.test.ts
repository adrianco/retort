import { after, before, describe, test } from 'node:test';
import assert from 'node:assert/strict';
import type { Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { createApp } from '../src/app.js';
import { SqliteBookStore } from '../src/store.js';

interface ApiResponse {
  status: number;
  body: unknown;
  location: string | null;
}

interface BookShape {
  id: number;
  title: string;
  author: string;
  year: number | null;
  isbn: string | null;
}

const store = new SqliteBookStore(':memory:');
let server: Server;
let baseUrl = '';

async function request(method: string, path: string, body?: unknown): Promise<ApiResponse> {
  const init: RequestInit = { method };
  if (body !== undefined) {
    init.headers = { 'content-type': 'application/json' };
    init.body = typeof body === 'string' ? body : JSON.stringify(body);
  }
  const res = await fetch(`${baseUrl}${path}`, init);
  const text = await res.text();
  return {
    status: res.status,
    body: text.length > 0 ? JSON.parse(text) : null,
    location: res.headers.get('location'),
  };
}

function booksOf(body: unknown): BookShape[] {
  assert.ok(Array.isArray(body), 'expected an array response body');
  return body as BookShape[];
}

before(async () => {
  const app = createApp(store);
  await new Promise<void>((resolve) => {
    server = app.listen(0, '127.0.0.1', () => resolve());
  });
  const { port } = server.address() as AddressInfo;
  baseUrl = `http://127.0.0.1:${port}`;
});

after(async () => {
  await new Promise<void>((resolve, reject) => {
    server.close((err) => (err ? reject(err) : resolve()));
  });
  store.close();
});

describe('GET /health', () => {
  test('returns 200 with status ok', async () => {
    const res = await request('GET', '/health');
    assert.equal(res.status, 200);
    const body = res.body as { status: string; uptimeSeconds: number };
    assert.equal(body.status, 'ok');
    assert.equal(typeof body.uptimeSeconds, 'number');
  });
});

describe('POST /books', () => {
  test('creates a book and returns 201 with a Location header', async () => {
    const res = await request('POST', '/books', {
      title: 'The Left Hand of Darkness',
      author: 'Ursula K. Le Guin',
      year: 1969,
      isbn: '978-0441478125',
    });
    assert.equal(res.status, 201);
    const book = res.body as BookShape;
    assert.ok(book.id > 0);
    assert.equal(res.location, `/books/${book.id}`);
    assert.equal(book.title, 'The Left Hand of Darkness');
    assert.equal(book.author, 'Ursula K. Le Guin');
    assert.equal(book.year, 1969);
    assert.equal(book.isbn, '978-0441478125');
  });

  test('creates a book with only the required fields', async () => {
    const res = await request('POST', '/books', { title: 'Minimal Book', author: 'Test Author' });
    assert.equal(res.status, 201);
    const book = res.body as BookShape;
    assert.equal(book.year, null);
    assert.equal(book.isbn, null);
  });

  test('accepts year as an all-digits string and coerces it to a number', async () => {
    const res = await request('POST', '/books', {
      title: 'String Year',
      author: 'Test Author',
      year: '1999',
    });
    assert.equal(res.status, 201);
    assert.equal((res.body as BookShape).year, 1999);
  });

  test('rejects a missing title with 400', async () => {
    const res = await request('POST', '/books', { author: 'Someone' });
    assert.equal(res.status, 400);
    const body = res.body as { error: string; details: string[] };
    assert.equal(body.error, 'validation_failed');
    assert.ok(body.details.some((d) => d.includes('title')), 'error mentions title');
  });

  test('rejects a missing author with 400', async () => {
    const res = await request('POST', '/books', { title: 'No Author Here' });
    assert.equal(res.status, 400);
    const body = res.body as { details: string[] };
    assert.ok(body.details.some((d) => d.includes('author')), 'error mentions author');
  });

  test('rejects a blank title with 400', async () => {
    const res = await request('POST', '/books', { title: '   ', author: 'Someone' });
    assert.equal(res.status, 400);
  });

  test('rejects a non-integer year with 400', async () => {
    const res = await request('POST', '/books', {
      title: 'Bad Year',
      author: 'Someone',
      year: 'not-a-year',
    });
    assert.equal(res.status, 400);
  });

  test('rejects a duplicate ISBN with 409', async () => {
    await request('POST', '/books', {
      title: 'Dup One',
      author: 'Test Author',
      isbn: '978-dup-test-1',
    });
    const res = await request('POST', '/books', {
      title: 'Dup Two',
      author: 'Test Author',
      isbn: '978-dup-test-1',
    });
    assert.equal(res.status, 409);
    assert.equal((res.body as { error: string }).error, 'duplicate_isbn');
  });

  test('rejects malformed JSON with 400', async () => {
    const res = await request('POST', '/books', '{not valid json');
    assert.equal(res.status, 400);
    assert.equal((res.body as { error: string }).error, 'invalid_json');
  });
});

describe('GET /books', () => {
  test('lists all books', async () => {
    await request('POST', '/books', {
      title: 'Listed Book One',
      author: 'Listing Author',
      isbn: '978-list-1',
    });
    const res = await request('GET', '/books');
    assert.equal(res.status, 200);
    const books = booksOf(res.body);
    assert.ok(books.length >= 1);
    assert.ok(books.some((b) => b.title === 'Listed Book One'));
  });

  test('filters by author (case-insensitive substring)', async () => {
    await request('POST', '/books', {
      title: 'Filter A',
      author: 'Zebra Filterworth',
      isbn: '978-filter-a',
    });
    await request('POST', '/books', {
      title: 'Filter B',
      author: 'ZEBRA Filterworth Jr',
      isbn: '978-filter-b',
    });
    await request('POST', '/books', {
      title: 'Filter C',
      author: 'Other Person',
      isbn: '978-filter-c',
    });

    const res = await request('GET', '/books?author=zebra%20filterworth');
    assert.equal(res.status, 200);
    const titles = booksOf(res.body)
      .map((b) => b.title)
      .sort();
    assert.deepEqual(titles, ['Filter A', 'Filter B']);
  });

  test('returns an empty array when the filter matches nothing', async () => {
    const res = await request('GET', '/books?author=no-such-author-xyz');
    assert.equal(res.status, 200);
    assert.deepEqual(booksOf(res.body), []);
  });
});

describe('GET /books/{id}', () => {
  test('returns a book by id', async () => {
    const created = await request('POST', '/books', {
      title: 'Fetch By Id',
      author: 'Id Person',
      isbn: '978-id-1',
    });
    const id = (created.body as BookShape).id;
    const res = await request('GET', `/books/${id}`);
    assert.equal(res.status, 200);
    assert.equal((res.body as BookShape).title, 'Fetch By Id');
  });

  test('returns 404 for an unknown id', async () => {
    const res = await request('GET', '/books/999999');
    assert.equal(res.status, 404);
    assert.equal((res.body as { error: string }).error, 'not_found');
  });

  test('returns 400 for a non-numeric id', async () => {
    const res = await request('GET', '/books/abc');
    assert.equal(res.status, 400);
  });
});

describe('PUT /books/{id}', () => {
  test('updates provided fields and keeps the rest', async () => {
    const created = await request('POST', '/books', {
      title: 'Original Title',
      author: 'Original Author',
      year: 1990,
      isbn: '978-put-1',
    });
    const id = (created.body as BookShape).id;
    const res = await request('PUT', `/books/${id}`, { title: 'Revised Title', year: 1991 });
    assert.equal(res.status, 200);
    const book = res.body as BookShape;
    assert.equal(book.title, 'Revised Title');
    assert.equal(book.author, 'Original Author');
    assert.equal(book.year, 1991);
    assert.equal(book.isbn, '978-put-1');
  });

  test('clears nullable fields when set to null', async () => {
    const created = await request('POST', '/books', {
      title: 'Clearable',
      author: 'Null Person',
      year: 2000,
      isbn: '978-put-2',
    });
    const id = (created.body as BookShape).id;
    const res = await request('PUT', `/books/${id}`, { year: null, isbn: null });
    assert.equal(res.status, 200);
    const book = res.body as BookShape;
    assert.equal(book.year, null);
    assert.equal(book.isbn, null);
  });

  test('an empty update body is a no-op', async () => {
    const created = await request('POST', '/books', {
      title: 'Noop Book',
      author: 'Nobody',
      isbn: '978-put-3',
    });
    const id = (created.body as BookShape).id;
    const res = await request('PUT', `/books/${id}`, {});
    assert.equal(res.status, 200);
    assert.equal((res.body as BookShape).title, 'Noop Book');
  });

  test('rejects an invalid update with 400', async () => {
    const created = await request('POST', '/books', {
      title: 'Will Fail Update',
      author: 'Nobody',
      isbn: '978-put-4',
    });
    const id = (created.body as BookShape).id;
    const res = await request('PUT', `/books/${id}`, { title: '' });
    assert.equal(res.status, 400);
  });

  test('rejects an update onto a duplicate ISBN with 409', async () => {
    await request('POST', '/books', {
      title: 'Isbn Holder',
      author: 'Holder',
      isbn: '978-put-held',
    });
    const created = await request('POST', '/books', {
      title: 'Will Clash',
      author: 'Clasher',
      isbn: '978-put-5',
    });
    const id = (created.body as BookShape).id;
    const res = await request('PUT', `/books/${id}`, { isbn: '978-put-held' });
    assert.equal(res.status, 409);
  });

  test('returns 404 for an unknown id', async () => {
    const res = await request('PUT', '/books/999999', { title: 'Ghost' });
    assert.equal(res.status, 404);
  });
});

describe('DELETE /books/{id}', () => {
  test('deletes a book with 204, then it is gone', async () => {
    const created = await request('POST', '/books', {
      title: 'Doomed Book',
      author: 'Bye Person',
      isbn: '978-del-1',
    });
    const id = (created.body as BookShape).id;

    const res = await request('DELETE', `/books/${id}`);
    assert.equal(res.status, 204);
    assert.equal(res.body, null);

    const afterGet = await request('GET', `/books/${id}`);
    assert.equal(afterGet.status, 404);

    const again = await request('DELETE', `/books/${id}`);
    assert.equal(again.status, 404);
  });
});

describe('fallbacks', () => {
  test('unknown routes return a JSON 404', async () => {
    const res = await request('GET', '/does-not-exist');
    assert.equal(res.status, 404);
    assert.equal((res.body as { error: string }).error, 'not_found');
  });
});
