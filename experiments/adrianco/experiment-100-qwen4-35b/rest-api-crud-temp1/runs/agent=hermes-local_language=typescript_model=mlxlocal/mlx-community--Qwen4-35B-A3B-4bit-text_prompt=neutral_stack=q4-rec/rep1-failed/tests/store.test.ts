/**
 * Unit tests for the BookStore data layer.
 *
 * Each test gets a fresh in-memory SQLite database so there is no shared state
 * between tests and ids always start at 1.
 */
import { describe, it, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { BookStore } from '../src/store';

describe('BookStore', () => {
  let store: BookStore;

  beforeEach(() => {
    store = new BookStore(':memory:');
  });

  afterEach(() => {
    store.close();
  });

  describe('create()', () => {
    it('inserts a book and returns it with a generated id', () => {
      const book = store.create({
        title: 'Dune',
        author: 'Frank Herbert',
        year: 1965,
        isbn: '978-0441013593',
      });
      assert.equal(book.id, 1);
      assert.equal(book.title, 'Dune');
      assert.equal(book.author, 'Frank Herbert');
      assert.equal(book.year, 1965);
      assert.equal(book.isbn, '978-0441013593');
    });

    it('stores null for omitted optional fields', () => {
      const book = store.create({ title: 'Soup', author: 'RW' });
      assert.equal(book.year, null);
      assert.equal(book.isbn, null);
    });

    it('trims nothing but preserves exact stored strings', () => {
      const book = store.create({ title: '  Dune  ', author: '  Herbert  ' });
      // storage is exact; the API layer is responsible for any normalization
      assert.equal(book.title, '  Dune  ');
    });

    it('assigns sequential ids', () => {
      const a = store.create({ title: 'A', author: 'Author A' });
      const b = store.create({ title: 'B', author: 'Author B' });
      assert.equal(a.id, 1);
      assert.equal(b.id, 2);
    });
  });

  describe('get()', () => {
    it('returns the book when it exists', () => {
      const created = store.create({ title: 'Dune', author: 'Frank Herbert', year: 1965 });
      const fetched = store.get(created.id);
      assert.ok(fetched);
      assert.equal(fetched?.id, created.id);
      assert.equal(fetched?.title, 'Dune');
    });

    it('returns null when the id does not exist', () => {
      const missing = store.get(999999);
      assert.equal(missing, null);
    });
  });

  describe('list()', () => {
    it('returns an empty array when there are no books', () => {
      const books = store.list();
      assert.deepEqual(books, []);
    });

    it('returns all books ordered by id', () => {
      store.create({ title: 'A', author: 'Author A' });
      store.create({ title: 'B', author: 'Author B' });
      const books = store.list();
      assert.equal(books.length, 2);
      assert.equal(books[0]!.title, 'A');
      assert.equal(books[1]!.title, 'B');
    });

    it('filters by author exactly, case-insensitively', () => {
      store.create({ title: 'Dune', author: 'Frank Herbert' });
      store.create({ title: 'Dune', author: 'frank herbert' });
      store.create({ title: 'Soup', author: 'A' });

      const matches = store.list('frank herbert');
      assert.equal(matches.length, 2);

      const caseVariant = store.list('Frank HerBERt');
      assert.equal(caseVariant.length, 2);
    });

    it('returns empty list when the filter matches nothing', () => {
      store.create({ title: 'Dune', author: 'Frank Herbert' });
      const books = store.list('NoSuchAuthor');
      assert.deepEqual(books, []);
    });

    it('treats an empty/blank filter as "no filter"', () => {
      store.create({ title: 'A', author: 'Author A' });
      assert.equal(store.list('').length, 1);
    });
  });

  describe('update()', () => {
    it('changes the requested fields of an existing book', () => {
      const created = store.create({ title: 'Dune', author: 'Herbert', year: 1965, isbn: 'x' });
      const updated = store.update(created.id, { title: 'Dune (revise)', year: 1970 });
      assert.ok(updated);
      assert.equal(updated?.title, 'Dune (revise)');
      assert.equal(updated?.author, 'Herbert');
      assert.equal(updated?.year, 1970);
      // untouched fields remain
      assert.equal(updated?.isbn, 'x');
    });

    it('clears a nullable field when null is provided', () => {
      store.create({ title: 'Dune', author: 'Herbert', year: 1965, isbn: 'x' });
      const updated = store.update(1, { isbn: null, year: null });
      assert.equal(updated?.isbn, null);
      assert.equal(updated?.year, null);
    });

    it('returns null when the id does not exist', () => {
      const updated = store.update(999999, { title: 'x' });
      assert.equal(updated, null);
    });

    it('returns the book (no write) when an empty update is applied', () => {
      const created = store.create({ title: 'Dune', author: 'Herbert' });
      const updated = store.update(created.id, {});
      assert.equal(updated?.title, 'Dune');
    });
  });

  describe('delete()', () => {
    it('removes and returns the book', () => {
      const created = store.create({ title: 'Dune', author: 'Herbert' });
      const deleted = store.delete(created.id);
      assert.ok(deleted);
      assert.equal(deleted?.id, created.id);
      // no longer retrievable
      assert.equal(store.get(created.id), null);
    });

    it('returns null when the id does not exist', () => {
      const deleted = store.delete(999999);
      assert.equal(deleted, null);
    });
  });

  describe('persistence', () => {
    it('survives close + reopen (file-backed)', () => {
      // using a temp file to verify data is actually persisted to disk
      const fs = require('node:fs') as typeof import('node:fs');
      const os = require('node:os') as typeof import('node:os');
      const path = require('node:path') as typeof import('node:path');
      const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'bookstore-')), 'test.db');

      const s1 = new BookStore(file);
      s1.create({ title: 'Persistent', author: 'Author' });
      s1.close();

      const s2 = new BookStore(file);
      const books = s2.list();
      assert.equal(books.length, 1);
      assert.equal(books[0]!.title, 'Persistent');
      s2.close();
      fs.rmSync(path.dirname(file), { recursive: true, force: true });
    });
  });
});