import { test } from 'node:test';
import assert from 'node:assert/strict';
import { BookStore } from '../src/store';

test('BookStore.create assigns an id and returns the stored record', () => {
  const store = new BookStore(':memory:');
  try {
    const book = store.create({
      title: 'The Hobbit',
      author: 'J.R.R. Tolkien',
      year: 1937,
      isbn: '978-0261103283',
    });
    assert.equal(book.id, 1);
    assert.equal(book.title, 'The Hobbit');
    assert.equal(book.author, 'J.R.R. Tolkien');
    assert.equal(book.year, 1937);
    assert.equal(book.isbn, '978-0261103283');
    assert.deepEqual(store.get(1), book);
  } finally {
    store.close();
  }
});

test('BookStore.create stores null for omitted optional fields', () => {
  const store = new BookStore(':memory:');
  try {
    const book = store.create({ title: 'Only Title', author: 'Only Author' });
    assert.equal(book.year, null);
    assert.equal(book.isbn, null);
  } finally {
    store.close();
  }
});

test('BookStore.list returns books ordered by id', () => {
  const store = new BookStore(':memory:');
  try {
    store.create({ title: 'A', author: 'Author One' });
    store.create({ title: 'B', author: 'Author Two' });
    store.create({ title: 'C', author: 'Author Three' });
    const books = store.list();
    assert.equal(books.length, 3);
    assert.deepEqual(
      books.map((b) => b.title),
      ['A', 'B', 'C'],
    );
  } finally {
    store.close();
  }
});

test('BookStore.list filters by author (case-insensitive substring)', () => {
  const store = new BookStore(':memory:');
  try {
    store.create({ title: 'The Hobbit', author: 'J.R.R. Tolkien' });
    store.create({ title: 'Silmarillion', author: 'J.R.R. Tolkien' });
    store.create({ title: 'Neuromancer', author: 'William Gibson' });

    assert.equal(store.list('tolkien').length, 2);
    assert.equal(store.list('TOLKIEN').length, 2);
    assert.equal(store.list('gibson').length, 1);
    assert.equal(store.list('rowan').length, 0);
    // Substring matches in the middle of the name too.
    assert.equal(store.list('r. tolkien').length, 2);
  } finally {
    store.close();
  }
});

test('BookStore.list treats LIKE wildcards in the filter literally', () => {
  const store = new BookStore(':memory:');
  try {
    store.create({ title: 'Alice', author: 'Alice' });
    // Unescaped, the pattern %Ali%%% would match "Alice" via the % wildcard.
    // With escaping it must match nothing.
    assert.equal(store.list('Ali%').length, 0);
    assert.equal(store.list('Ali_').length, 0);

    store.create({ title: '100% Real', author: '100% Real Author' });
    assert.equal(store.list('100%').length, 1);
  } finally {
    store.close();
  }
});

test('BookStore.get returns undefined for missing ids', () => {
  const store = new BookStore(':memory:');
  try {
    assert.equal(store.get(42), undefined);
  } finally {
    store.close();
  }
});

test('BookStore.update replaces fields and keeps the id', () => {
  const store = new BookStore(':memory:');
  try {
    const book = store.create({ title: 'Old', author: 'Old Author', year: 1900 });
    const updated = store.update(book.id, {
      title: 'New',
      author: 'New Author',
      year: 2020,
      isbn: '123',
    });
    assert.ok(updated);
    assert.equal(updated.id, book.id);
    assert.equal(updated.title, 'New');
    assert.equal(updated.author, 'New Author');
    assert.equal(updated.year, 2020);
    assert.equal(updated.isbn, '123');
    // Clearing optional fields via null works.
    const cleared = store.update(book.id, { title: 'New', author: 'New Author' });
    assert.ok(cleared);
    assert.equal(cleared.year, null);
    assert.equal(cleared.isbn, null);
  } finally {
    store.close();
  }
});

test('BookStore.update returns undefined for missing ids', () => {
  const store = new BookStore(':memory:');
  try {
    assert.equal(store.update(999, { title: 'X', author: 'Y' }), undefined);
  } finally {
    store.close();
  }
});

test('BookStore.delete reports whether a row was removed', () => {
  const store = new BookStore(':memory:');
  try {
    const book = store.create({ title: 'Doomed', author: 'Nobody' });
    assert.equal(store.delete(999), false);
    assert.equal(store.delete(book.id), true);
    assert.equal(store.get(book.id), undefined);
    assert.equal(store.count(), 0);
  } finally {
    store.close();
  }
});

test('BookStore persists to a file database across reopenings', () => {
  const path = `${process.env.TMPDIR ?? require('node:os').tmpdir()}/book-store-test-${Date.now()}.db`;
  const first = new BookStore(path);
  const created = first.create({ title: 'Persisted', author: 'Disk Author', year: 2024 });
  first.close();

  const second = new BookStore(path);
  try {
    assert.deepEqual(second.get(created.id), created);
    assert.equal(second.list('disk').length, 1);
  } finally {
    second.close();
    require('node:fs').rmSync(path, { force: true });
  }
});
