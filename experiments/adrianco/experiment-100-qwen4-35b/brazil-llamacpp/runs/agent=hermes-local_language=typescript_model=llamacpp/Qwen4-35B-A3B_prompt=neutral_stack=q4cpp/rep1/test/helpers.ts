/**
 * Shared test helper: one DataStore per test process (loading takes ~300ms).
 * The data directory is resolved relative to this file so tests work no
 * matter which cwd the test runner uses.
 */

import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadDataStore, type DataStore } from '../src/store.js';

const here = dirname(fileURLToPath(import.meta.url));
export const DATA_DIR = join(here, '..', 'data', 'kaggle');

let cached: DataStore | null = null;

export function getStore(): DataStore {
  if (!cached) cached = loadDataStore(DATA_DIR);
  return cached;
}
