/**
 * Feature: dataset-wide statistics and team rankings.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import { datasetStats, teamRankings } from '../src/queries.ts';

describe('Feature: dataset statistics', () => {
  const store = getStore();

  it('Scenario: aggregate stats over the canonical match set', () => {
    const res = datasetStats(store, {});
    // Canonical set: 16712 matches, of which 16612 have usable results.
    assert.equal(res.matchesWithResult, 16612);
    assert.equal(res.homeWins + res.draws + res.awayWins, res.matchesWithResult);
    assert.ok(res.avgGoals > 2 && res.avgGoals < 3);
    assert.ok(res.homeWinRate > 40 && res.homeWinRate < 60);
  });

  it('Scenario: biggest win is São Paulo 9-1 over 4 de Julho (2021 Copa do Brasil)', () => {
    const res = datasetStats(store, {});
    const win = res.biggestWins[0];
    assert.ok(win);
    assert.equal(win.homeGoals, 9);
    assert.equal(win.awayGoals, 1);
    assert.equal(win.margin, 8);
    assert.equal(win.season, 2021);
    assert.match(win.competition, /Copa do Brasil/i);
  });

  it('Scenario: highest scoring match is Bahia 4-7 Santos (2003)', () => {
    const res = datasetStats(store, {});
    const hs = res.highestScoring;
    assert.ok(hs);
    assert.equal(hs.homeGoals + hs.awayGoals, 11);
    assert.equal(hs.season, 2003);
  });

  it('Scenario: Brasileirao-only averages match the known figures', () => {
    const res = datasetStats(store, { family: 'brasileirao' });
    assert.equal(res.matchesWithResult, 8321);
    assert.equal(res.avgGoals.toFixed(2), '2.57');
    assert.ok(Math.abs(res.homeWinRate - 49.7) < 0.1);
  });

  it('Scenario: season comparison reports champions', () => {
    const res = datasetStats(store, {
      family: 'brasileirao',
      compareSeasons: [2018, 2019],
    });
    assert.ok(res.comparisons);
    assert.equal(res.comparisons.length, 2);
    assert.equal(res.comparisons[0]?.champion, 'Palmeiras (80 pts)');
    assert.equal(res.comparisons[1]?.champion, 'Flamengo (90 pts)');
  });
});

describe('Feature: team rankings', () => {
  const store = getStore();

  it('Scenario: top scorers in the 2019 Brasileirao', () => {
    const res = teamRankings(store, {
      metric: 'goals_for',
      family: 'brasileirao',
      season: 2019,
      limit: 3,
    });
    assert.equal(res.rows.length, 3);
    assert.deepEqual(
      res.rows.map((r) => [r.teamKey, r.value]),
      [['flamengo', 86], ['gremio', 64], ['palmeiras', 61]],
    );
  });

  it('Scenario: rows are sorted by the metric and counts are consistent', () => {
    const res = teamRankings(store, { metric: 'points', season: 2019, limit: 20 });
    let prev = Infinity;
    for (const r of res.rows) {
      assert.ok(r.value <= prev, 'rows must be sorted descending');
      prev = r.value;
      assert.equal(r.wins + r.draws + r.losses, r.played);
      assert.ok(r.awayWins <= r.awayPlayed);
      assert.ok(r.homeWins <= r.homePlayed);
    }
  });

  it('Scenario: best away record is restricted to Brazilian clubs when asked', () => {
    const res = teamRankings(store, {
      metric: 'away_win_rate',
      minMatches: 10,
      limit: 5,
      brazilianOnly: true,
    });
    assert.ok(res.rows.length > 0);
    assert.equal(res.rows[0]?.teamKey, 'amazonas');
    assert.ok((res.rows[0]?.value ?? 0) > 50);
    for (const r of res.rows) {
      assert.ok(store.isBrazilianClub(r.teamKey), `${r.teamKey} should be a Brazilian club`);
    }
  });

  it('Scenario: win-rate metrics stay within 0-100', () => {
    const res = teamRankings(store, { metric: 'win_rate', season: 2019, limit: 20 });
    for (const r of res.rows) {
      assert.ok(r.value >= 0 && r.value <= 100);
    }
  });

  it('Scenario: min_matches filters out small samples', () => {
    const res = teamRankings(store, {
      metric: 'wins',
      season: 2019,
      minMatches: 30,
      limit: 50,
    });
    for (const r of res.rows) {
      assert.ok(r.played >= 30);
    }
  });
});