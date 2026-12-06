/**
 * Feature: Query performance
 *
 * Specification requirements:
 *  - simple lookups respond in < 2 seconds
 *  - aggregate queries respond in < 5 seconds
 *  - no timeout errors
 *
 * The server loads its datasets once at startup; these tests measure both
 * the one-time load and per-query latency.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { DataStore } from '../src/store.js';
import { searchMatches } from '../src/queries/matches.js';
import { getStandings } from '../src/queries/competitions.js';
import { teamStats } from '../src/queries/teams.js';
import { searchPlayers } from '../src/queries/players.js';
import { leagueSummary, biggestWins } from '../src/queries/stats.js';
import { DATA_DIR, getStore } from './helpers.js';

const SIMPLE_LIMIT_MS = 2000;
const AGGREGATE_LIMIT_MS = 5000;

test('Scenario: dataset load completes well within the aggregate budget', () => {
  const started = performance.now();
  const store = new DataStore(DATA_DIR).load();
  const elapsed = performance.now() - started;
  assert.ok(store.matches.length > 20000);
  assert.ok(elapsed < AGGREGATE_LIMIT_MS, `load took ${elapsed.toFixed(0)}ms`);
});

test('Scenario: simple lookups respond in < 2s', () => {
  const store = getStore();
  // Team + season lookup.
  let started = performance.now();
  const matches = searchMatches(store, { team: 'Palmeiras', season: '2019', limit: 50 });
  let elapsed = performance.now() - started;
  assert.ok(matches.length > 0);
  assert.ok(elapsed < SIMPLE_LIMIT_MS, `searchMatches took ${elapsed.toFixed(0)}ms`);

  // Player name lookup.
  started = performance.now();
  const players = searchPlayers(store, { name: 'Neymar', limit: 25 });
  elapsed = performance.now() - started;
  assert.ok(players.length > 0);
  assert.ok(elapsed < SIMPLE_LIMIT_MS, `searchPlayers took ${elapsed.toFixed(0)}ms`);
});

test('Scenario: aggregate queries respond in < 5s', () => {
  const store = getStore();
  const started = performance.now();
  const table = getStandings(store, 'brasileirao', '2019');
  const stats = teamStats(store, { team: 'Flamengo' });
  const summary = leagueSummary(store, { competition: 'brasileirao', season: '2019' });
  const wins = biggestWins(store, { limit: 10 });
  const elapsed = performance.now() - started;
  assert.ok(table && stats && summary && wins.length > 0);
  assert.ok(elapsed < AGGREGATE_LIMIT_MS, `aggregates took ${elapsed.toFixed(0)}ms`);
});

test('Scenario: repeated queries stay fast (no pathological rescan)', () => {
  const store = getStore();
  const started = performance.now();
  for (let i = 0; i < 20; i++) {
    searchMatches(store, { team: 'Corinthians', season: '2018', limit: 50 });
  }
  const elapsed = performance.now() - started;
  assert.ok(elapsed < SIMPLE_LIMIT_MS, `20 searches took ${elapsed.toFixed(0)}ms`);
});
