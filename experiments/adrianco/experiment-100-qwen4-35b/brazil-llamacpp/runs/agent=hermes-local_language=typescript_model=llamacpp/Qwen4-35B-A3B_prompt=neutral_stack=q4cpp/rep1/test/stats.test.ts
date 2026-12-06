/**
 * Feature: Statistical Analysis
 *
 * League averages, home/away splits, biggest wins, season comparisons,
 * venue records and form strings.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  bestVenueRecord,
  biggestWins,
  compareSeasons,
  highestScoringMatches,
  leagueSummary,
  recentForm,
} from '../src/queries/stats.js';
import { getStore } from './helpers.js';

test('Scenario: Average goals per match in the Brasileirão (spec example)', () => {
  const store = getStore();
  const summary = leagueSummary(store, { competition: 'brasileirao', season: '2019' });
  assert.ok(summary);
  assert.equal(summary.matches, 380);
  assert.equal(summary.goals, 876);
  assert.equal(summary.avgGoalsPerMatch, 2.31);
  assert.equal(summary.homeWinRate, 48.4);
  assert.equal(summary.homeWins + summary.awayWins + summary.draws, 380);
});

test('Scenario: All-competition summary uses the richest dataset', () => {
  const store = getStore();
  const summary = leagueSummary(store);
  assert.ok(summary);
  assert.equal(summary.source, 'BR-Football-Dataset.csv');
  assert.ok(summary.matches > 10000);
  assert.ok(summary.avgGoalsPerMatch > 1 && summary.avgGoalsPerMatch < 4);
});

test('Scenario: Biggest wins are sorted by goal margin', () => {
  const store = getStore();
  const wins = biggestWins(store, { limit: 10 });
  assert.equal(wins.length, 10);
  for (let i = 1; i < wins.length; i++) {
    const prev = Math.abs((wins[i - 1]!.homeGoals) - wins[i - 1]!.awayGoals);
    const cur = Math.abs(wins[i]!.homeGoals - wins[i]!.awayGoals);
    assert.ok(prev >= cur, 'margins descending');
  }
  assert.ok(Math.abs(wins[0]!.homeGoals - wins[0]!.awayGoals) >= 7);
});

test('Scenario: Highest scoring matches', () => {
  const store = getStore();
  const matches = highestScoringMatches(store, { limit: 5 });
  assert.equal(matches.length, 5);
  const totals = matches.map((m) => m.homeGoals + m.awayGoals);
  for (let i = 1; i < totals.length; i++) {
    assert.ok(totals[i - 1]! >= totals[i]!);
  }
});

test('Scenario: Compare the 2018 and 2019 seasons (spec example)', () => {
  const store = getStore();
  const cmp = compareSeasons(store, '2018', '2019', 'brasileirao');
  assert.ok(cmp.seasonA && cmp.seasonB);
  assert.equal(cmp.seasonA.matches, 380);
  assert.equal(cmp.seasonB.matches, 380);
  assert.ok(cmp.seasonB.avgGoalsPerMatch > cmp.seasonA.avgGoalsPerMatch, '2019 outscored 2018');
});

test('Scenario: Which team has the best home/away record? (spec example)', () => {
  const store = getStore();
  const home = bestVenueRecord(store, { venue: 'home', competition: 'brasileirao', season: '2019', limit: 5 });
  assert.ok(home.length > 0);
  assert.equal(home[0]!.team, 'Flamengo');
  assert.equal(home[0]!.winRate, 89.5);
  for (let i = 1; i < home.length; i++) {
    assert.ok(home[i - 1]!.winRate >= home[i]!.winRate);
  }
  const away = bestVenueRecord(store, { venue: 'away', competition: 'brasileirao', season: '2019', limit: 5 });
  assert.equal(away[0]!.team, 'Flamengo');
  assert.equal(away[0]!.winRate, 57.9);
});

test('Scenario: Venue records respect the requested venue', () => {
  const store = getStore();
  const away = bestVenueRecord(store, { venue: 'away', competition: 'brasileirao', season: '2019', limit: 0 });
  // Santos finished 2019 with 22 away points-worth of results; sanity check
  // one known row: every team played 19 away games in a 20-team season.
  for (const row of away) {
    assert.equal(row.matches, 19);
    assert.ok(row.winRate >= 0 && row.winRate <= 100);
  }
});

test('Scenario: Recent form string', () => {
  const store = getStore();
  const { form, matches } = recentForm(store, 'Flamengo', 5);
  assert.ok(form.length > 0);
  const chars = form.split('-');
  assert.ok(chars.length > 0);
  for (const ch of chars) assert.ok(['W', 'D', 'L'].includes(ch), `form char ${ch}`);
  assert.equal(chars.length, Math.min(5, matches.length));
});

test('Scenario: Unknown filters return null/empty instead of throwing', () => {
  const store = getStore();
  assert.equal(leagueSummary(store, { competition: 'brasileirao', season: '1999' }), null);
  assert.deepEqual(biggestWins(store, { season: '1999', limit: 5 }), []);
  assert.deepEqual(bestVenueRecord(store, { venue: 'home', season: '1999' }), []);
});
