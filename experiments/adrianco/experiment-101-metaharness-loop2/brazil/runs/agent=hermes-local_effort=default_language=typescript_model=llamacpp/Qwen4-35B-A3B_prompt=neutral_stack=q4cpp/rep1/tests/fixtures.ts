/**
 * Shared test fixture: one DataStore/QueryEngine instance for the whole
 * suite (loading ~20MB of CSVs once keeps tests fast).
 */

import * as path from "node:path";
import { DataStore } from "../src/store.js";
import { QueryEngine } from "../src/query.js";

export const DATA_DIR = path.resolve(import.meta.dirname, "..", "data", "kaggle");

let store: DataStore | null = null;
let engine: QueryEngine | null = null;

export function getEngine(): QueryEngine {
  if (!engine) {
    store = new DataStore(DATA_DIR).load();
    engine = new QueryEngine(store);
  }
  return engine;
}

export function getStore(): DataStore {
  getEngine();
  return store!;
}