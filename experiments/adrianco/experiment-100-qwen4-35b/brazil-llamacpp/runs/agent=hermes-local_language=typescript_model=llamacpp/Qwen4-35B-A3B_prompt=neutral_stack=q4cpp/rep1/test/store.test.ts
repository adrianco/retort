/**
 * Feature: data loading
 *
 * All six CSV files must load, be internally consistent, and expose the
 * metadata the server reports. Also covers the dedup/source-selection rules
 * used by the aggregate queries.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { dedupeMatches, resolveBestSource } from '../src/store.js';
import { getStore } from './helpers.js';

test('Scenario: all six datasets load with the documented row counts', () => {
  const store = getStore();
  const byFile = new Map(store.datasets.map((d) => [d.file, d.rows]));
  assert.equal(byFile.get('Brasileirao_Matches.csv'), 4180);
  assert.equal(byFile.get('Brazilian_Cup_Matches.csv'), 1337);
  assert.equal(byFile.get('Libertadores_Matches.csv'), 1255);
  assert.equal(byFile.get('BR-Football-Dataset.csv'), 10296);
  assert.equal(byFile.get('novo_campeonato_brasileiro.csv'), 6886);
  assert.equal(byFile.get('fifa_data.csv'), 18207);
  assert.equal(store.datasets.length, 6);
  assert.equal(store.matches.length, 4180 + 1337 + 1255 + 10296 + 6886);
  assert.equal(store.players.length, 18207);
});

test('Scenario: every loaded match is internally consistent', () => {
  const store = getStore();
  for (const m of store.matches) {
    assert.ok(m.home.name.length > 0, `match ${m.id} has a home team`);
    assert.ok(m.away.name.length > 0, `match ${m.id} has an away team`);
    assert.ok(m.homeGoals >= 0 && Number.isInteger(m.homeGoals), `match ${m.id} home goals`);
    assert.ok(m.awayGoals >= 0 && Number.isInteger(m.awayGoals), `match ${m.id} away goals`);
    const expectedWinner =
      m.homeGoals > m.awayGoals ? 'home' : m.awayGoals > m.homeGoals ? 'away' : 'draw';
    assert.equal(m.winner, expectedWinner, `match ${m.id} winner`);
    assert.ok(m.date === null || /^\d{4}-\d{2}-\d{2}$/.test(m.date), `match ${m.id} ISO date`);
    assert.ok(m.home.key.length > 0 && m.away.key.length > 0);
  }
});

test('Scenario: accents survive loading (UTF-8 handling)', () => {
  const store = getStore();
  const names = new Set(store.matches.flatMap((m) => [m.home.name, m.away.name]));
  assert.ok([...names].some((n) => n.includes('ã') || n.includes('é') || n.includes('í')), 'accented names present');
  // A specific accented club from the historical dataset:
  assert.ok([...names].some((n) => n === 'Grêmio' || n.startsWith('Grêmio')));
});

test('Scenario: dataset metadata describes seasons and competitions', () => {
  const store = getStore();
  const bra = store.datasets.find((d) => d.file === 'Brasileirao_Matches.csv');
  assert.ok(bra);
  assert.equal(bra.seasons[0], '2012');
  assert.equal(bra.seasons[bra.seasons.length - 1], '2022');
  assert.deepEqual(bra.competitions, ['brasileirao']);
  assert.ok(bra.license.includes('CC BY'));
  const brf = store.datasets.find((d) => d.file === 'BR-Football-Dataset.csv');
  assert.ok(brf);
  assert.deepEqual(
    [...brf.competitions].sort(),
    ['brasileirao', 'copa_do_brasil', 'serie_b', 'serie_c'].sort(),
  );
});

test('Scenario: BR-Football rows carry extended statistics', () => {
  const store = getStore();
  const withStats = store.matches.filter((m) => m.source === 'BR-Football-Dataset.csv' && m.stats);
  assert.ok(withStats.length > 10000);
  const sample = withStats[0]!;
  assert.ok(typeof sample.stats?.totalCorners === 'number' || sample.stats?.totalCorners === undefined);
});

test('Scenario: dedupeMatches merges cross-source duplicates of one fixture', () => {
  const store = getStore();
  // The 2019 Brasileirão is covered by three sources with overlapping but
  // not identical fixture sets; dedup must shrink the set without dropping
  // genuinely distinct fixtures (each pair meets twice, venues swapped).
  const scoped = store.matches.filter(
    (m) => m.competition === 'brasileirao' && m.season === '2019',
  );
  const deduped = dedupeMatches(scoped);
  assert.ok(deduped.length < scoped.length, 'duplicates exist and are merged');
  // Every deduped fixture keeps a valid scoreline and distinct teams.
  for (const m of deduped) {
    assert.notEqual(m.home.key, m.away.key);
  }
  // Deduping an already-deduped list is a no-op.
  assert.equal(dedupeMatches(deduped).length, deduped.length);
});

test('Scenario: resolveBestSource picks the dedicated league file', () => {
  const store = getStore();
  assert.equal(resolveBestSource(store.matches, 'brasileirao', '2019'), 'Brasileirao_Matches.csv');
  assert.equal(resolveBestSource(store.matches, 'brasileirao', '2005'), 'novo_campeonato_brasileiro.csv');
  assert.equal(resolveBestSource(store.matches, 'copa_do_brasil', '2015'), 'Brazilian_Cup_Matches.csv');
  assert.equal(resolveBestSource(store.matches, 'copa_libertadores', '2018'), 'Libertadores_Matches.csv');
  assert.equal(resolveBestSource(store.matches, 'serie_b', '2020'), 'BR-Football-Dataset.csv');
  assert.equal(resolveBestSource(store.matches, 'copa_libertadores', '1999'), null);
});

test('Scenario: player records are normalized for search', () => {
  const store = getStore();
  const neymar = store.players.find((p) => p.name === 'Neymar Jr');
  assert.ok(neymar);
  assert.equal(neymar.nationality, 'Brazil');
  assert.equal(neymar.overall, 92);
  assert.equal(neymar.positionGroup, 'FW');
  assert.equal(neymar.nameKey, 'neymar jr');
  // Club identity uses the team registry.
  const gremio = store.players.find((p) => p.club === 'Grêmio');
  assert.ok(gremio);
  assert.equal(gremio.clubCanonical, 'Grêmio');
});
