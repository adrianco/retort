import request from 'supertest';
import { createApp } from '../src/app';
import { resetDb } from '../src/db';
import fs from 'fs';
import os from 'os';
import path from 'path';

const app = createApp();

const TEST_DB_PATH = path.join(os.tmpdir(), `test-books-${process.pid}.db`);

beforeEach(() => {
  process.env.DB_PATH = TEST_DB_PATH;
  resetDb();
  try { fs.unlinkSync(TEST_DB_PATH); } catch { /* ignore */ }
  try { fs.unlinkSync(TEST_DB_PATH + '-wal'); } catch { /* ignore */ }
  try { fs.unlinkSync(TEST_DB_PATH + '-shm'); } catch { /* ignore */ }
});

afterAll(() => {
  resetDb();
});

function sampleBook(overrides: Record<string, unknown> = {}) {
  return {
    title: 'The Pragmatic Programmer',
    author: 'Andrew Hunt',
    year: 1999,
    isbn: '978-0201616224',
    ...overrides
  };
}

describe('POST /books', () => {
  it('creates a book and returns 201 with the created book', async () => {
    const res = await request(app)
      .post('/books')
      .send(sampleBook());

    expect(res.status).toBe(201);
    expect(res.body).toMatchObject({
      id: expect.any(Number),
      title: 'The Pragmatic Programmer',
      author: 'Andrew Hunt',
      year: 1999,
      isbn: '978-0201616224'
    });
  });

  it('creates a book with only required fields', async () => {
    const res = await request(app)
      .post('/books')
      .send({ title: 'Dune', author: 'Frank Herbert' });

    expect(res.status).toBe(201);
    expect(res.body.title).toBe('Dune');
    expect(res.body.author).toBe('Frank Herbert');
    expect(res.body.year).toBeNull();
    expect(res.body.isbn).toBeNull();
  });

  it('rejects a book without a title (400)', async () => {
    const res = await request(app)
      .post('/books')
      .send({ author: 'Some Author' });

    expect(res.status).toBe(400);
    expect(res.body.error).toMatch(/title/i);
  });

  it('rejects a book without an author (400)', async () => {
    const res = await request(app)
      .post('/books')
      .send({ title: 'Some Book' });

    expect(res.status).toBe(400);
    expect(res.body.error).toMatch(/author/i);
  });

  it('rejects an empty title (400)', async () => {
    const res = await request(app)
      .post('/books')
      .send({ title: '   ', author: 'Some Author' });

    expect(res.status).toBe(400);
  });

  it('rejects an invalid year (400)', async () => {
    const res = await request(app)
      .post('/books')
      .send(sampleBook({ year: 'not-a-number' }));

    expect(res.status).toBe(400);
    expect(res.body.error).toMatch(/year/i);
  });
});

describe('GET /books', () => {
  beforeEach(async () => {
    await request(app).post('/books').send(sampleBook({ title: 'Book A', author: 'Alice' }));
    await request(app).post('/books').send(sampleBook({ title: 'Book B', author: 'Bob' }));
    await request(app).post('/books').send(sampleBook({ title: 'Book C', author: 'Alice' }));
  });

  it('lists all books', async () => {
    const res = await request(app).get('/books');

    expect(res.status).toBe(200);
    expect(Array.isArray(res.body)).toBe(true);
    expect(res.body).toHaveLength(3);
  });

  it('filters books by author (exact substring match)', async () => {
    const res = await request(app).get('/books?author=Alice');

    expect(res.status).toBe(200);
    expect(res.body).toHaveLength(2);
    expect(res.body.every((b: { author: string }) => b.author === 'Alice')).toBe(true);
  });

  it('returns an empty array when no books match the filter', async () => {
    const res = await request(app).get('/books?author=Nonexistent');

    expect(res.status).toBe(200);
    expect(res.body).toEqual([]);
  });
});

describe('GET /books/:id', () => {
  it('returns a single book by id', async () => {
    const created = await request(app).post('/books').send(sampleBook());

    const res = await request(app).get(`/books/${created.body.id}`);

    expect(res.status).toBe(200);
    expect(res.body).toMatchObject({
      id: created.body.id,
      title: created.body.title
    });
  });

  it('returns 404 for a non-existent book', async () => {
    const res = await request(app).get('/books/99999');

    expect(res.status).toBe(404);
    expect(res.body.error).toMatch(/not found/i);
  });

  it('returns 400 for an invalid id', async () => {
    const res = await request(app).get('/books/abc');

    expect(res.status).toBe(400);
  });
});

describe('PUT /books/:id', () => {
  it('updates a book and returns the updated book', async () => {
    const created = await request(app).post('/books').send(sampleBook());

    const res = await request(app)
      .put(`/books/${created.body.id}`)
      .send({ title: 'Updated Title', year: 2024 });

    expect(res.status).toBe(200);
    expect(res.body.title).toBe('Updated Title');
    expect(res.body.year).toBe(2024);
    expect(res.body.author).toBe(created.body.author); // unchanged
  });

  it('returns 404 when updating a non-existent book', async () => {
    const res = await request(app)
      .put('/books/99999')
      .send({ title: 'Nope' });

    expect(res.status).toBe(404);
  });

  it('rejects an update with an empty title (400)', async () => {
    const created = await request(app).post('/books').send(sampleBook());

    const res = await request(app)
      .put(`/books/${created.body.id}`)
      .send({ title: '' });

    expect(res.status).toBe(400);
  });
});

describe('DELETE /books/:id', () => {
  it('deletes a book and returns 204', async () => {
    const created = await request(app).post('/books').send(sampleBook());

    const res = await request(app).delete(`/books/${created.body.id}`);

    expect(res.status).toBe(204);

    // Confirm it is gone
    const check = await request(app).get(`/books/${created.body.id}`);
    expect(check.status).toBe(404);
  });

  it('returns 404 when deleting a non-existent book', async () => {
    const res = await request(app).delete('/books/99999');

    expect(res.status).toBe(404);
  });
});

describe('unknown routes', () => {
  it('returns 404 for an unknown path', async () => {
    const res = await request(app).get('/nonexistent');

    expect(res.status).toBe(404);
    expect(res.body.error).toMatch(/not found/i);
  });
});