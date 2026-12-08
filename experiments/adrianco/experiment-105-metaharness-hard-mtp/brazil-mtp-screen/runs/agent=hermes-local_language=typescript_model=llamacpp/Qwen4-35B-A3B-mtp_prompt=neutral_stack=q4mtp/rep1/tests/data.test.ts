/**
 * Data loading tests against the real CSV files in data/kaggle/.
 * Verifies: all six files load, row counts, "NA" result handling, the
 * canonical de-duplication, and the derived indexes.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';

describe('Data loading', () => {
  const store = getStore();

  it('loads all six CSV files', () => {
    assert.equal(store.sources.length, 6);
    const byId = new Map(store.sources.map((s) => [s.id, s.rows]));
    assert.equal(byId.get('brasileirao'), 4180);
    assert.equal(byId.get('cup'), 1337);
    assert.equal(byId.get('libertadores'), 1255);
    assert.equal(byId.get('brfootball'), 10296);
    assert.equal(byId.get('historic'), 6886);
    assert.equal(byId.get('fifa'), 18207);
  });

  it('loads every match row and player', () => {
    assert.equal(store.matches.length, 4180 + 1337 + 1255 + 10296 + 6886);
    assert.equal(store.players.length, 18207);
  });

  it('builds a de-duplicated canonical set smaller than the raw total', () => {
    assert.ok(store.canonical.length > 10000);
    assert.ok(store.canonical.length < store.matches.length);
    // Every canonical match must also exist in the full set.
    const ids = new Set(store.matches.map((m) => m.id));
    for (const m of store.canonical.slice(0, 500)) {
      assert.ok(ids.has(m.id), `canonical match ${m.id} missing from full set`);
    }
  });

  it('keeps matches with unavailable results (NA goals) as null, not 0', () => {
    const naBrasileirao = store.matches.filter(
      (m) => m.source === 'brasileirao' && (m.homeGoals === null || m.awayGoals === null),
    );
    assert.equal(naBrasileirao.length, 82);
    const naCup = store.matches.filter(
      (m) => m.source === 'cup' && (m.homeGoals === null || m.awayGoals === null),
    );
    assert.equal(naCup.length, 16);
    const naLib = store.matches.filter(
      (m) => m.source === 'libertadores' && (m.homeGoals === null || m.awayGoals === null),
    );
    assert.equal(naLib.length, 2);
    // Sanity: a null-goal match is still a real fixture with teams and date.
    const sample = naBrasileirao[0];
    assert.ok(sample && sample.home.key !== '' && sample.away.key !== '');
  });

  it('normalises dates from all source formats to ISO', () => {
    for (const m of store.canonical) {
      if (m.date !== null) {
        assert.match(m.date, /^\d{4}-\d{2}-\d{2}$/, `bad date ${m.date} in ${m.id}`);
      }
    }
    // The historic file uses DD/MM/YYYY — check one converted row.
    const historic = store.matches.find((m) => m.source === 'historic');
    assert.ok(historic && historic.date !== null);
    assert.match(historic.date as string, /^20(0[3-9]|1[0-9])-/);
  });

  it('parses seasons, including "NA" as null', () => {
    const libNa = store.matches.filter((m) => m.source === 'libertadores' && m.season === null);
    assert.ok(libNa.length > 0, 'expected some Libertadores rows without a season');
    const br = store.canonical.filter((m) => m.family === 'brasileirao');
    for (const m of br) {
      assert.ok(m.season === null || (m.season >= 2003 && m.season <= 2023));
    }
  });

  it('exposes team indexes', () => {
    assert.ok(store.isKnownMatchTeam('flamengo'));
    assert.ok(store.isKnownMatchTeam('palmeiras'));
    assert.ok(!store.isKnownMatchTeam('real-madrid'));
    // Brazilian competition clubs vs foreign Libertadores-only clubs.
    assert.ok(store.isBrazilianClub('cruzeiro'));
    assert.ok(store.isBrazilianClub('santos'));
    assert.ok(!store.isBrazilianClub('boca-juniors'));
    assert.ok(store.matchesForTeamKey('flamengo').length > 100);
  });

  it('covers Brasileirao seasons 2003-2023 in the canonical set', () => {
    const seasons = store.seasonsForFamily('brasileirao');
    assert.ok(seasons.includes(2003));
    assert.ok(seasons.includes(2019));
    assert.ok(seasons.includes(2023));
  });

  it('picks a most-common display name per team key', () => {
    const display = store.displayForTeamKey('palmeiras');
    assert.ok(display.length > 0);
    assert.equal(display.toLowerCase(), 'palmeiras');
  });

  it('loads players with parsed ratings', () => {
    const neymar = store.players.find((p) => p.name === 'Neymar Jr');
    assert.ok(neymar);
    assert.equal(neymar?.overall, 92);
    assert.equal(neymar?.nationality, 'Brazil');
    assert.ok(Object.keys(neymar?.skills ?? {}).length > 10);
    assert.ok(Object.keys(neymar?.positionRatings ?? {}).length > 10);
  });

  it('loads within a reasonable time (performance budget)', () => {
    assert.ok(store.loadTimeMs < 5000, `load took ${store.loadTimeMs}ms`);
  });
});