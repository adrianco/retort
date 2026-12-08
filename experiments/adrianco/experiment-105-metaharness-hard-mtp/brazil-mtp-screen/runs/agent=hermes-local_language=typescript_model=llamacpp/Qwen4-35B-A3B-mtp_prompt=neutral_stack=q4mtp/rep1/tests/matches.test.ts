/**
 * Feature: match search
 *
 * Scenario-driven tests for the search_matches query layer, exercised
 * against the real Kaggle datasets.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import { searchMatches } from '../src/queries.ts';
import { normalizeTeam, teamsMatch } from '../src/normalize.ts';

describe('Feature: match search', () => {
  const store = getStore();

  it('Scenario: a team in a season returns only that team\u2019s matches', () => {
    const res = searchMatches(store, { team: 'Palmeiras', season: 2023, limit: 500 });
    assert.equal(res.total, 43);
    assert.ok(res.matches.length > 0);
    const pal = normalizeTeam('Palmeiras');
    for (const m of res.matches) {
      assert.ok(
        teamsMatch(m.home, pal) || teamsMatch(m.away, pal),
        `unexpected team in result: ${m.home.display} vs ${m.away.display}`,
      );
    }
  });

  it('Scenario: name variants of the same club return identical results', () => {
    const a = searchMatches(store, { team: 'Palmeiras', season: 2019, limit: 500 });
    const b = searchMatches(store, { team: 'Palmeiras-SP', season: 2019, limit: 500 });
    const c = searchMatches(store, { team: 'Palmeiras SP', season: 2019, limit: 500 });
    assert.equal(a.total, b.total);
    assert.equal(a.total, c.total);
    assert.ok(a.total > 30);
  });

  it('Scenario: two-team search with an opponent filter', () => {
    const res = searchMatches(store, {
      team: 'Flamengo',
      opponent: 'Fluminense',
      season: 2019,
      limit: 500,
    });
    assert.equal(res.total, 2);
    const fla = normalizeTeam('Flamengo');
    const flu = normalizeTeam('Fluminense');
    for (const m of res.matches) {
      const sides = [teamsMatch(m.home, fla) && teamsMatch(m.away, flu), teamsMatch(m.home, flu) && teamsMatch(m.away, fla)];
      assert.ok(sides.some(Boolean), `unexpected fixture: ${m.home.display} vs ${m.away.display}`);
    }
  });

  it('Scenario: date range filter is inclusive and ISO-bounded', () => {
    const res = searchMatches(store, {
      team: 'Flamengo',
      dateFrom: '2019-05-01',
      dateTo: '2019-05-31',
      limit: 500,
    });
    assert.ok(res.total > 0);
    for (const m of res.matches) {
      assert.ok(m.date !== null);
      assert.ok((m.date as string) >= '2019-05-01');
      assert.ok((m.date as string) <= '2019-05-31');
    }
  });

  it('Scenario: competition family filter', () => {
    const res = searchMatches(store, { team: 'Cruzeiro', family: 'libertadores', limit: 500 });
    assert.ok(res.total > 0);
    for (const m of res.matches) {
      assert.equal(m.family, 'libertadores');
    }
  });

  it('Scenario: cup round filter', () => {
    const res = searchMatches(store, { family: 'copa-do-brasil', round: '8', limit: 500 });
    assert.ok(res.total > 0);
    for (const m of res.matches) {
      assert.equal(m.round, '8');
    }
  });

  it('Scenario: Libertadores stage filter (2018 final)', () => {
    const res = searchMatches(store, { family: 'libertadores', season: 2018, stage: 'final', limit: 500 });
    assert.ok(res.total >= 1);
    for (const m of res.matches) {
      assert.match((m.stage ?? '').toLowerCase(), /final/);
    }
  });

  it('Scenario: derby-only filter finds classic rivalries', () => {
    const res = searchMatches(store, { derbyOnly: true, season: 2019, limit: 500 });
    assert.equal(res.total, 10);
    const knownDerbyPairs = new Set([
      'flamengo|fluminense', // Fla-Flu
      'gremio|internacional', // Gre-Nal
      'flamengo|vasco', // Clássico dos Milhões
      'atletico-mineiro|cruzeiro', // Clássico Mineiro
    ]);
    for (const m of res.matches) {
      const pair = [m.home.key, m.away.key].sort().join('|');
      assert.ok(knownDerbyPairs.has(pair), `unexpected derby pair ${pair}`);
    }
  });

  it('Scenario: source filter restricts to one file', () => {
    const res = searchMatches(store, { source: 'historic', season: 2003, limit: 500 });
    assert.equal(res.total, 552);
    for (const m of res.matches) {
      assert.equal(m.source, 'historic');
    }
  });

  it('Scenario: limit truncates and reports truncation', () => {
    const res = searchMatches(store, { team: 'Palmeiras', season: 2023, limit: 5 });
    assert.equal(res.shown, 5);
    assert.equal(res.truncated, true);
    assert.equal(res.matches.length, 5);
  });

  it('Scenario: unknown team yields no matches', () => {
    const res = searchMatches(store, { team: 'Nonexistent FC', limit: 10 });
    assert.equal(res.total, 0);
    assert.equal(res.matches.length, 0);
  });

  it('Scenario: every match line carries date, score and competition context', () => {
    const res = searchMatches(store, { team: 'Santos', season: 2020, limit: 20 });
    for (const m of res.matches) {
      assert.ok(m.date !== null && m.date !== undefined);
      assert.ok(m.season === 2020 || m.season === null);
      assert.ok(m.family !== undefined);
    }
  });
});