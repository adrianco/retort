import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { it } from 'node:test';
import { BookRepository } from '../src/repository.ts';

it('persists books to disk, creating the parent directory if needed', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'books-'));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, 'data', 'books.db');

  const first = new BookRepository(path);
  const { id } = first.create({ title: 'Dune', author: 'Frank Herbert', year: 1965, isbn: null });
  first.close();

  const second = new BookRepository(path);
  assert.equal(second.get(id)?.title, 'Dune');
  second.close();
});
