import assert from 'node:assert/strict';
import { once } from 'node:events';
import type { Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { afterEach, beforeEach, describe, it } from 'node:test';
import { createApp } from '../src/app.ts';
import { BookRepository } from '../src/repository.ts';

const DUNE = { title: 'Dune', author: 'Frank Herbert', year: 1965, isbn: '978-0-441-17271-9' };
const EMMA = { title: 'Emma', author: 'Jane Austen', year: 1815, isbn: '978-0-14-143958-7' };

let books: BookRepository;
let server: Server;
let baseUrl: string;

// Each test gets a real HTTP server on a free port with its own in-memory database.
beforeEach(async () => {
  books = new BookRepository(':memory:');
  server = createApp(books).listen(0, '127.0.0.1');
  await once(server, 'listening');
  baseUrl = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

afterEach(async () => {
  server.closeAllConnections();
  server.close();
  await once(server, 'close');
  try {
    books.close();
  } catch {
    // Already closed by a test that simulates a database failure.
  }
});

async function request(method: string, path: string, body?: unknown) {
  const init: RequestInit = { method };
  if (body !== undefined) {
    init.headers = { 'Content-Type': 'application/json' };
    init.body = typeof body === 'string' ? body : JSON.stringify(body);
  }
  return send(path, init);
}

async function send(path: string, init: RequestInit) {
  const res = await fetch(baseUrl + path, init);
  const text = await res.text();
  if (text) assert.match(res.headers.get('content-type') ?? '', /^application\/json/);
  const json: any = text ? JSON.parse(text) : undefined;
  return { status: res.status, headers: res.headers, body: json };
}

const invalidFields = (body: { details: { field: string }[] }) =>
  body.details.map((detail) => detail.field);

describe('GET /health', () => {
  it('reports ok while the database is reachable', async () => {
    const res = await request('GET', '/health');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { status: 'ok' });
  });

  it('reports 503 when the database is not reachable', async (t) => {
    t.mock.method(console, 'error', () => {});
    books.close();
    const res = await request('GET', '/health');
    assert.equal(res.status, 503);
    assert.deepEqual(res.body, { status: 'unavailable' });
  });
});

describe('POST /books', () => {
  it('creates a book and returns it with its location', async () => {
    const res = await request('POST', '/books', DUNE);
    assert.equal(res.status, 201);
    assert.deepEqual(res.body, { id: 1, ...DUNE });
    assert.equal(res.headers.get('location'), '/books/1');

    const fetched = await request('GET', '/books/1');
    assert.deepEqual(fetched.body, res.body);
  });

  it('needs only title and author, and trims whitespace', async () => {
    const res = await request('POST', '/books', { title: '  Beowulf ', author: ' Anonymous ' });
    assert.equal(res.status, 201);
    assert.deepEqual(res.body, {
      id: 1,
      title: 'Beowulf',
      author: 'Anonymous',
      year: null,
      isbn: null,
    });
  });

  it('reports every missing required field and stores nothing', async () => {
    const res = await request('POST', '/books', { year: 1965 });
    assert.equal(res.status, 400);
    assert.deepEqual(res.body, {
      error: 'Validation failed',
      details: [
        { field: 'title', message: 'is required' },
        { field: 'author', message: 'is required' },
      ],
    });
    assert.deepEqual((await request('GET', '/books')).body, []);
  });

  for (const [field, value] of [
    ['title', ''],
    ['title', '   '],
    ['title', 42],
    ['author', null],
    ['author', ['Frank Herbert']],
    ['year', '1965'],
    ['year', 1965.5],
    ['year', -1],
    ['year', 10000],
    ['isbn', 9780441172719],
    ['isbn', ''],
  ] as const) {
    it(`rejects ${field} = ${JSON.stringify(value)}`, async () => {
      const res = await request('POST', '/books', { ...DUNE, [field]: value });
      assert.equal(res.status, 400);
      assert.deepEqual(invalidFields(res.body), [field]);
    });
  }

  it('rejects bodies that are not JSON objects', async () => {
    for (const body of ['{"title": ', '"Dune"', '[]']) {
      const res = await request('POST', '/books', body);
      assert.equal(res.status, 400, body);
      assert.ok(res.body.error, body);
    }
  });

  it('rejects other content types with 415', async () => {
    const res = await send('/books', {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain' },
      body: JSON.stringify(DUNE),
    });
    assert.equal(res.status, 415);
  });

  it('stores SQL metacharacters literally', async () => {
    const title = `'); DROP TABLE books; --`;
    const res = await request('POST', '/books', { title, author: `O'Brien` });
    assert.equal(res.status, 201);
    assert.equal((await request('GET', '/books/1')).body.title, title);
  });
});

describe('GET /books', () => {
  const titles = async (path: string) => {
    const res = await request('GET', path);
    assert.equal(res.status, 200);
    return res.body.map((book: { title: string }) => book.title);
  };

  it('returns an empty array when there are no books', async () => {
    const res = await request('GET', '/books');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, []);
  });

  it('lists all books in creation order', async () => {
    await request('POST', '/books', DUNE);
    await request('POST', '/books', EMMA);
    const res = await request('GET', '/books');
    assert.deepEqual(res.body, [
      { id: 1, ...DUNE },
      { id: 2, ...EMMA },
    ]);
  });

  it('filters by author, matching part of the name in any case', async () => {
    await request('POST', '/books', DUNE);
    await request('POST', '/books', EMMA);
    await request('POST', '/books', { title: 'Germinal', author: 'Émile Zola' });

    assert.deepEqual(await titles('/books?author=Jane%20Austen'), ['Emma']);
    assert.deepEqual(await titles('/books?author=herbert'), ['Dune']);
    assert.deepEqual(await titles(`/books?author=${encodeURIComponent('émile')}`), ['Germinal']);
    assert.deepEqual(await titles('/books?author=Tolkien'), []);
    assert.deepEqual(await titles('/books?author='), ['Dune', 'Emma', 'Germinal']);
  });

  it('does not treat % and _ in the filter as wildcards', async () => {
    await request('POST', '/books', DUNE);
    assert.deepEqual(await titles('/books?author=%25'), []);
    assert.deepEqual(await titles('/books?author=_'), []);
  });

  it('rejects a repeated author filter', async () => {
    assert.equal((await request('GET', '/books?author=a&author=b')).status, 400);
  });
});

describe('PUT /books/:id', () => {
  it('replaces the book, clearing omitted optional fields', async () => {
    await request('POST', '/books', DUNE);
    await request('POST', '/books', EMMA);

    const update = { title: 'Dune Messiah', author: 'Frank Herbert', year: 1969 };
    const res = await request('PUT', '/books/1', update);
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { id: 1, ...update, isbn: null });

    assert.deepEqual((await request('GET', '/books')).body, [res.body, { id: 2, ...EMMA }]);
  });

  it('ignores an id in the body', async () => {
    await request('POST', '/books', DUNE);
    const res = await request('PUT', '/books/1', { ...EMMA, id: 99 });
    assert.deepEqual(res.body, { id: 1, ...EMMA });
  });

  it('rejects invalid input and leaves the book unchanged', async () => {
    await request('POST', '/books', DUNE);
    const res = await request('PUT', '/books/1', { title: 'No author' });
    assert.equal(res.status, 400);
    assert.deepEqual(invalidFields(res.body), ['author']);
    assert.deepEqual((await request('GET', '/books/1')).body, { id: 1, ...DUNE });
  });
});

describe('DELETE /books/:id', () => {
  it('deletes only the given book and never reuses its ID', async () => {
    await request('POST', '/books', DUNE);
    await request('POST', '/books', EMMA);

    const res = await request('DELETE', '/books/2');
    assert.equal(res.status, 204);
    assert.equal(res.body, undefined);
    assert.equal((await request('GET', '/books/2')).status, 404);
    assert.equal((await request('GET', '/books/1')).status, 200);

    assert.equal((await request('POST', '/books', EMMA)).body.id, 3);
  });
});

describe('errors', () => {
  for (const method of ['GET', 'PUT', 'DELETE']) {
    const body = method === 'PUT' ? DUNE : undefined;

    it(`${method} returns 404 for an unknown book`, async () => {
      const res = await request(method, '/books/123', body);
      assert.equal(res.status, 404);
      assert.deepEqual(res.body, { error: 'Book not found' });
    });

    it(`${method} returns 400 for a malformed ID`, async () => {
      for (const id of ['abc', '0', '-1', '1.5', '1e3', '99999999999999999999']) {
        assert.equal((await request(method, `/books/${id}`, body)).status, 400, id);
      }
    });
  }

  it('returns a JSON 404 for unknown routes', async () => {
    const res = await request('GET', '/nope');
    assert.equal(res.status, 404);
    assert.deepEqual(res.body, { error: 'No route for GET /nope' });
  });

  it('returns 500 without leaking internals when the database fails', async (t) => {
    const log = t.mock.method(console, 'error', () => {});
    books.close();
    const res = await request('GET', '/books');
    assert.equal(res.status, 500);
    assert.deepEqual(res.body, { error: 'Internal server error' });
    assert.equal(log.mock.callCount(), 1);
  });
});
