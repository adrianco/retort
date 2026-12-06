import request from 'supertest';
import { createApp } from '../src/app';
import { resetDb } from '../src/db';
import fs from 'fs';
import os from 'os';
import path from 'path';

const app = createApp();

const TEST_DB_PATH = path.join(os.tmpdir(), `test-health-${process.pid}.db`);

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

describe('GET /health', () => {
  it('returns 200 with status ok', async () => {
    const res = await request(app).get('/health');

    expect(res.status).toBe(200);
    expect(res.body).toEqual({ status: 'ok' });
    expect(res.headers['content-type']).toMatch(/json/);
  });
});