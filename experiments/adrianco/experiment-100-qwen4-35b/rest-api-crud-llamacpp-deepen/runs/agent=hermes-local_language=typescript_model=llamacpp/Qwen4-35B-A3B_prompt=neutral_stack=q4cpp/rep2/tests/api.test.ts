import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';
import type { AddressInfo } from 'node:net';
import { createApp } from '../src/app';
import { BookStore } from '../src/db';

interface ApiResponse {
  status: number;
  body: any;
  headers: Headers;
}

/**
 * Integration tests: a real Express app is started on an ephemeral port with
 * a temporary SQLite database, and every endpoint is exercised over HTTP.
 */
describe('Book API (integration)', () => {
  let server: http.Server;
  let store: BookStore;
  let baseUrl: string;
  let tmpDir: string;

  async function api(
    method: string,
    pathName: string,
    body?: unknown,
    extraHeaders: Record<string, string> = {}
  ): Promise<ApiResponse> {
    const headers: Record<string, string> = { ...extraHeaders };
    const init: RequestInit = { method, headers };
    if (body !== undefined) {
      headers['Content-Type'] = 'application/json';
      init.body = typeof body === 'string' ? body : JSON.stringify(body);
    }
    const res = await fetch(baseUrl + pathName, init);
    const text = await res.text();
    let parsed: any;
    if (text) {
      try {
        parsed = JSON.parse(text);
      } catch {
        parsed = text;
      }
    }
    return { status: res.status, body: parsed, headers: res.headers };
  }

  before(async () => {
    tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'book-api-test-'));
    store = new BookStore(path.join(tmpDir, 'books.db'));
    const app = createApp(store);
    await new Promise<void>((resolve) => {
      server = app.listen(0, '127.0.0.1', () => resolve());
    });
    const address = server.address() as AddressInfo;
    baseUrl = `http://127.0.0.1:${address.port}`;
  });

  after(async () => {
    await new Promise<void>((resolve, reject) => {
      server.close((err) => (err ? reject(err) : resolve()));
    });
    store.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  });

  it('GET /health returns ok', async () => {
    const res = await api('GET', '/health');
    assert.equal(res.status, 200);
    assert.deepEqual(res.body, { status: 'ok' });
  });

  it('POST /books creates a book and returns 201 with its id', async () => {
    const res = await api('POST', '/books', {
      title: 'Dune',
      author: 'Frank Herbert',
      year: 1965,
      isbn: '978-0441013593',
    });
    assert.equal(res.status, 201);
    assert.equal(typeof res.body.id, 'number');
    assert.ok(res.body.id > 0);
    assert.equal(res.body.title, 'Dune');
    assert.equal(res.body.author, 'Frank Herbert');
    assert.equal(res.body.year, 1965);
    assert.equal(res.body.isbn, '978-0441013593');
    assert.match(res.headers.get('location') ?? '', /^\/books\/\d+$/);
  });

  it('POST /books requires title and author', async () => {
    const noTitle = await api('POST', '/books', { author: 'Someone' });
    assert.equal(noTitle.status, 400);
    assert.match(String(noTitle.body.error), /title/i);

    const noAuthor = await api('POST', '/books', { title: 'Some Book' });
    assert.equal(noAuthor.status, 400);
    assert.match(String(noAuthor.body.error), /author/i);

    const empty = await api('POST', '/books', {});
    assert.equal(empty.status, 400);

    const blank = await api('POST', '/books', { title: '   ', author: '  ' });
    assert.equal(blank.status, 400);
  });

  it('POST /books rejects a non-integer year', async () => {
    const res = await api('POST', '/books', {
      title: 'Bad Year',
      author: 'Nobody',
      year: 'nineteen',
    });
    assert.equal(res.status, 400);
    assert.match(String(res.body.error), /year/i);
  });

  it('POST /books accepts a book with only the required fields', async () => {
    const res = await api('POST', '/books', { title: 'Minimalist', author: 'Ada Test' });
    assert.equal(res.status, 201);
    assert.equal(res.body.year, null);
    assert.equal(res.body.isbn, null);
  });

  it('GET /books lists all books', async () => {
    await api('POST', '/books', { title: 'Listed A', author: 'List Author One' });
    await api('POST', '/books', { title: 'Listed B', author: 'List Author Two' });
    const res = await api('GET', '/books');
    assert.equal(res.status, 200);
    assert.ok(Array.isArray(res.body));
    const titles = res.body.map((b: any) => b.title);
    assert.ok(titles.includes('Listed A'));
    assert.ok(titles.includes('Listed B'));
    for (const book of res.body) {
      assert.equal(typeof book.id, 'number');
      assert.equal(typeof book.title, 'string');
      assert.equal(typeof book.author, 'string');
    }
  });

  it('GET /books?author= filters by author (case-insensitive substring)', async () => {
    await api('POST', '/books', { title: 'Filter One', author: 'Zorro Zucchini' });
    await api('POST', '/books', { title: 'Filter Two', author: 'Marina Mushroom' });

    const res = await api('GET', '/books?author=zucchini');
    assert.equal(res.status, 200);
    assert.equal(res.body.length, 1);
    assert.equal(res.body[0].title, 'Filter One');

    const none = await api('GET', '/books?author=definitely-not-an-author');
    assert.equal(none.status, 200);
    assert.deepEqual(none.body, []);
  });

  it('GET /books/:id returns a single book', async () => {
    const created = await api('POST', '/books', {
      title: 'Fetchable',
      author: 'Fetcher Test',
      year: 2001,
    });
    const res = await api('GET', `/books/${created.body.id}`);
    assert.equal(res.status, 200);
    assert.equal(res.body.id, created.body.id);
    assert.equal(res.body.title, 'Fetchable');
    assert.equal(res.body.author, 'Fetcher Test');
    assert.equal(res.body.year, 2001);
  });

  it('GET /books/:id returns 404 for unknown ids', async () => {
    const res = await api('GET', '/books/999999');
    assert.equal(res.status, 404);
    assert.ok(res.body.error);
  });

  it('PUT /books/:id updates only the provided fields', async () => {
    const created = await api('POST', '/books', {
      title: 'Original Title',
      author: 'Original Author',
      year: 1999,
      isbn: '111-222333444',
    });
    const id = created.body.id;

    const res = await api('PUT', `/books/${id}`, { title: 'Revised Title', year: 2000 });
    assert.equal(res.status, 200);
    assert.equal(res.body.title, 'Revised Title');
    assert.equal(res.body.year, 2000);
    assert.equal(res.body.author, 'Original Author'); // untouched
    assert.equal(res.body.isbn, '111-222333444'); // untouched

    const fetched = await api('GET', `/books/${id}`);
    assert.equal(fetched.body.title, 'Revised Title');
  });

  it('PUT /books/:id returns 404 for unknown ids and 400 for invalid bodies', async () => {
    const missing = await api('PUT', '/books/999999', { title: 'Ghost' });
    assert.equal(missing.status, 404);

    const invalid = await api('PUT', '/books/1', { title: '' });
    assert.equal(invalid.status, 400);

    const noFields = await api('PUT', '/books/1', {});
    assert.equal(noFields.status, 400);
  });

  it('DELETE /books/:id removes a book', async () => {
    const created = await api('POST', '/books', { title: 'Doomed', author: 'Doom Author' });
    const id = created.body.id;

    const del = await api('DELETE', `/books/${id}`);
    assert.equal(del.status, 204);

    const gone = await api('GET', `/books/${id}`);
    assert.equal(gone.status, 404);

    const twice = await api('DELETE', `/books/${id}`);
    assert.equal(twice.status, 404);
  });

  it('returns a JSON 404 for unknown routes', async () => {
    const res = await api('GET', '/nope');
    assert.equal(res.status, 404);
    assert.ok(res.body.error);
  });

  it('returns 400 for malformed JSON bodies', async () => {
    const res = await api('POST', '/books', '{not valid json', {
      'Content-Type': 'application/json',
    });
    assert.equal(res.status, 400);
    assert.ok(res.body.error);
  });
});

/**
 * Unit tests: the BookStore data-access layer driven directly, without HTTP.
 */
describe('BookStore (unit)', () => {
  let unitStore: BookStore;
  let unitTmpDir: string;

  before(() => {
    unitTmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'book-store-test-'));
    unitStore = new BookStore(path.join(unitTmpDir, 'store.db'));
  });

  after(() => {
    unitStore.close();
    fs.rmSync(unitTmpDir, { recursive: true, force: true });
  });

  it('persists books across CRUD operations', () => {
    const book = unitStore.create({
      title: 'Unit Test Book',
      author: 'Unit Author',
      year: 2020,
      isbn: 'unit-isbn',
    });
    assert.ok(book.id > 0);
    assert.equal(unitStore.count(), 1);

    const updated = unitStore.update(book.id, { title: 'Unit Test Book, 2nd ed' });
    assert.equal(updated?.title, 'Unit Test Book, 2nd ed');
    assert.equal(updated?.author, 'Unit Author');

    assert.equal(unitStore.get(book.id)?.title, 'Unit Test Book, 2nd ed');
    assert.equal(unitStore.list('unit author').length, 1);
    assert.equal(unitStore.list('no such author').length, 0);

    assert.equal(unitStore.remove(book.id), true);
    assert.equal(unitStore.remove(book.id), false);
    assert.equal(unitStore.get(book.id), undefined);
    assert.equal(unitStore.count(), 0);
  });

  it('returns undefined/false for missing books', () => {
    assert.equal(unitStore.update(424242, { title: 'x' }), undefined);
    assert.equal(unitStore.remove(424242), false);
  });
});
