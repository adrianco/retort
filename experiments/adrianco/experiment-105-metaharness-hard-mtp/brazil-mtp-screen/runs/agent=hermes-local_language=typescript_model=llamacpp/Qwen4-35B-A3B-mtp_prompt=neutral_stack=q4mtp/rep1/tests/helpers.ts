/**
 * Shared test helper: a single DataStore instance per test file process.
 * Loading takes ~0.5s, so each file caches it after the first use.
 */

import { DataStore } from '../src/data.ts';

let cached: DataStore | null = null;

export function getStore(): DataStore {
  if (cached === null) {
    cached = new DataStore();
  }
  return cached;
}