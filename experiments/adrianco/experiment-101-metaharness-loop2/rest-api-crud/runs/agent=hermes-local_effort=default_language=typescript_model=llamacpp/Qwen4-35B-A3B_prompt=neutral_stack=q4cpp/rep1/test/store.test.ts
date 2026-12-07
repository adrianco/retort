import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DuplicateIsbnError, SqliteBookStore } from '../src/store.js';

function tempDb(): { path: string; cleanup: () => void } {
  const dir = mkdtempSync(join(tmpdir(), 'book-api-store-'));
  return { path: join(dir, 'books.db'), cleanup: () => rmSync(dir, { recursive: true, force: true }) };
}

test('create / get / update / remove round-trip', () => {
  const { path, cleanup } = tempDb();
  const store = new SqliteBookStore(path);
  try {
    const created = store.create({
      title: 'Dune',
      author: 'Frank Herbert',
      year: 1965,
      isbn: '978-0441013593',
    });
    assert.ok(created.id > 0);
    assert.deepEqual(store.get(created.id), created);

    const updated = store.update(created.id, { title: 'Dune (Reissue)' });
    assert.equal(updated?.title, 'Dune (Reissue)');
    assert.equal(updated?.author, 'Frank Herbert', 'unpatched fields are preserved');
    assert.equal(updated?.isbn, '978-0441013593');

    assert.equal(store.remove(created.id), true);
    assert.equal(store.get(created.id), undefined);
    assert.equal(store.remove(created.id), false, 'deleting a missing id reports false');
  } finally {
    store.close();
    cleanup();
  }
});

test('data persists across store reopen (file-backed SQLite)', () => {
  const { path, cleanup } = tempDb();
  const store = new SqliteBookStore(path);
  store.create({ title: 'Neuromancer', author: 'William Gibson', year: 1984, isbn: null });
  store.close();

  const reopened = new SqliteBookStore(path);
  try {
    const books = reopened.list();
    assert.equal(books.length, 1);
    assert.equal(books[0]?.title, 'Neuromancer');
    assert.equal(books[0]?.year, 1984);
    assert.equal(books[0]?.isbn, null);
  } finally {
    reopened.close();
    cleanup();
  }
});

test('author filter is a case-insensitive substring match', () => {
  const store = new SqliteBookStore(':memory:');
  try {
    store.create({ title: 'A Wizard of Earthsea', author: 'Ursula K. Le Guin' });
    store.create({ title: 'The Dispossessed', author: 'Ursula K. Le Guin' });
    store.create({ title: 'Neuromancer', author: 'William Gibson' });

    assert.equal(store.list('ursula').length, 2);
    assert.equal(store.list('GIBSON').length, 1);
    assert.equal(store.list('le guin').length, 2);
    assert.equal(store.list('nobody').length, 0);
    assert.equal(store.list().length, 3, 'no filter lists everything');
    assert.equal(store.list('   ').length, 3, 'whitespace-only filter lists everything');
  } finally {
    store.close();
  }
});

test('duplicate ISBN is rejected at the storage layer', () => {
  const store = new SqliteBookStore(':memory:');
  try {
    store.create({ title: 'Snow Crash', author: 'Neal Stephenson', isbn: '978-0553380958' });
    assert.throws(
      () => store.create({ title: 'Clone Codex', author: 'Neal Stephenson', isbn: '978-0553380958' }),
      DuplicateIsbnError,
    );
    // NULL ISBNs are not unique-constrained: multiple books may omit isbn.
    store.create({ title: 'Book A', author: 'Someone' });
    store.create({ title: 'Book B', author: 'Someone Else' });
  } finally {
    store.close();
  }
});

test('update can clear nullable fields with explicit null', () => {
  const store = new SqliteBookStore(':memory:');
  try {
    const book = store.create({
      title: 'Clearable',
      author: 'Null Person',
      year: 2000,
      isbn: '978-0000000001',
    });
    const updated = store.update(book.id, { year: null, isbn: null });
    assert.equal(updated?.year, null);
    assert.equal(updated?.isbn, null);
    assert.equal(updated?.title, 'Clearable');
  } finally {
    store.close();
  }
});
