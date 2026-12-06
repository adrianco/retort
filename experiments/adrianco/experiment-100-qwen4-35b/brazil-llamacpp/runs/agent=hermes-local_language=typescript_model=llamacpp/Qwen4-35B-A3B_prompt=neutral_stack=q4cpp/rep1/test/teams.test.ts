/**
 * Feature: Team Queries
 *
 * BDD scenarios: records, goals, venue splits, per-competition breakdowns.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { aggregateRecord, matchesForTeam, teamRanking, teamStats } from '../src/queries/teams.js';
import { teamMatchesQuery } from '../src/normalize.js';
import { getStore } from './helpers.js';
import type { Match } from '../src/types.js';

test('Scenario: Get team statistics for a season', () => {
  // Given the match data is loaded
  const store = getStore();
  // When I request statistics for "Palmeiras" in season "2019" (Brasileirão)
  const stats = teamStats(store, { team: 'Palmeiras', competition: 'brasileirao', season: '2019' });
  // Then I should receive wins, losses, draws, and goals
  const r = stats.record;
  assert.equal(r.matches, 38, 'a full Brasileirão season is 38 matches');
  assert.equal(r.wins + r.draws + r.losses, 38);
  assert.ok(r.goalsFor >= 0 && r.goalsAgainst >= 0);
  assert.equal(r.points, r.wins * 3 + r.draws);
  assert.ok(r.winRate >= 0 && r.winRate <= 100);
  // The numbers come from one coherent dataset.
  assert.deepEqual(stats.sources, ['Brasileirao_Matches.csv']);
});

test('Scenario: Home record for a club and season (spec example shape)', () => {
  const store = getStore();
  const stats = teamStats(store, {
    team: 'Corinthians',
    competition: 'brasileirao',
    season: '2022',
    venue: 'home',
  });
  const r = stats.record;
  assert.ok(r.matches > 0 && r.matches <= 20, 'roughly a half-season of home games');
  assert.equal(r.wins + r.draws + r.losses, r.matches);
  // Every counted match must have Corinthians at home.
  for (const m of matchesForTeam(store, {
    team: 'Corinthians',
    competition: 'brasileirao',
    season: '2022',
    venue: 'home',
  })) {
    assert.ok(teamMatchesQuery(m.home, 'Corinthians'));
  }
});

test('Scenario: Goals for/against are consistent with the match list', () => {
  const store = getStore();
  const stats = teamStats(store, { team: 'Flamengo', competition: 'brasileirao', season: '2019' });
  const matches = matchesForTeam(store, { team: 'Flamengo', competition: 'brasileirao', season: '2019' });
  let gf = 0;
  let ga = 0;
  for (const m of matches) {
    const flamIsHome = teamMatchesQuery(m.home, 'Flamengo');
    gf += flamIsHome ? m.homeGoals : m.awayGoals;
    ga += flamIsHome ? m.awayGoals : m.homeGoals;
  }
  assert.equal(stats.record.goalsFor, gf);
  assert.equal(stats.record.goalsAgainst, ga);
});

test('Scenario: Which team scored the most goals in a season', () => {
  const store = getStore();
  const ranking = teamRanking(store, {
    competition: 'brasileirao',
    season: '2019',
    metric: 'goalsFor',
    limit: 3,
  });
  assert.equal(ranking.length, 3);
  assert.ok(ranking[0]!.goalsFor >= ranking[1]!.goalsFor);
  assert.ok(ranking[1]!.goalsFor >= ranking[2]!.goalsFor);
  // Flamengo scored the most in the 2019 Brasileirão (86 goals).
  assert.equal(ranking[0]!.team, 'Flamengo');
  assert.equal(ranking[0]!.goalsFor, 86);
});

test('Scenario: Ranking by points matches the standings champion', () => {
  const store = getStore();
  const ranking = teamRanking(store, { competition: 'brasileirao', season: '2019', metric: 'points', limit: 1 });
  assert.equal(ranking[0]!.team, 'Flamengo');
  assert.equal(ranking[0]!.points, 90);
});

test('Scenario: Per-competition breakdown spans competitions', () => {
  const store = getStore();
  const stats = teamStats(store, { team: 'Flamengo' }); // all competitions, all seasons
  assert.ok(stats.byCompetition.length >= 2, 'Flamengo appears in multiple competitions');
  const totalFromParts = stats.byCompetition.reduce((s, c) => s + c.record.matches, 0);
  assert.ok(totalFromParts >= stats.record.matches, 'breakdown covers the whole record');
});

test('Scenario: aggregateRecord computes W/D/L from a match list', () => {
  const mk = (hg: number, ag: number): Match =>
    ({
      homeGoals: hg,
      awayGoals: ag,
      home: { raw: 'A', name: 'A', canonical: null, state: null, core: 'a', key: 'a' },
      away: { raw: 'B', name: 'B', canonical: null, state: null, core: 'b', key: 'b' },
    }) as Match;
  const record = aggregateRecord('A', [mk(2, 1), mk(0, 3), mk(1, 1)]);
  assert.equal(record.matches, 3);
  assert.equal(record.wins, 1);
  assert.equal(record.losses, 1);
  assert.equal(record.draws, 1);
  assert.equal(record.goalsFor, 3);
  assert.equal(record.goalsAgainst, 5);
  assert.equal(record.points, 4);
});

test('Scenario: Away-only records only count away matches', () => {
  const store = getStore();
  const stats = teamStats(store, { team: 'Santos', competition: 'brasileirao', season: '2019', venue: 'away' });
  const matches = matchesForTeam(store, { team: 'Santos', competition: 'brasileirao', season: '2019', venue: 'away' });
  assert.equal(stats.record.matches, matches.length);
  for (const m of matches) {
    assert.ok(teamMatchesQuery(m.away, 'Santos'));
  }
});
