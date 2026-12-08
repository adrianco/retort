/**
 * Feature: team queries — head-to-head records, team statistics,
 * competition breakdowns.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import { headToHead, teamStats, teamCompetitions } from '../src/queries.ts';

describe('Feature: head-to-head', () => {
  const store = getStore();

  it('Scenario: Fla-Flu record across the whole dataset', () => {
    const res = headToHead(store, 'Flamengo', 'Fluminense');
    assert.equal(res.total, 44);
    assert.equal(res.summary.aWins, 18); // Flamengo
    assert.equal(res.summary.bWins, 14); // Fluminense
    assert.equal(res.summary.draws, 12);
    assert.equal(res.summary.aWins + res.summary.bWins + res.summary.draws + res.summary.unavailable, res.total);
    assert.ok(res.firstMatch !== null);
    assert.ok(res.lastMatch !== null);
  });

  it('Scenario: head-to-head is symmetric', () => {
    const ab = headToHead(store, 'Palmeiras', 'Santos');
    const ba = headToHead(store, 'Santos', 'Palmeiras');
    assert.equal(ab.total, ba.total);
    assert.equal(ab.summary.aWins, ba.summary.bWins);
    assert.equal(ab.summary.bWins, ba.summary.aWins);
  });

  it('Scenario: head-to-head can be scoped to a season', () => {
    const res = headToHead(store, 'Flamengo', 'Fluminense', { season: 2019 });
    assert.equal(res.total, 2);
  });
});

describe('Feature: team statistics', () => {
  const store = getStore();

  it('Scenario: Corinthians home record in 2022 (all competitions)', () => {
    const res = teamStats(store, 'Corinthians', { season: 2022, venue: 'home' });
    assert.equal(res.record.matches, 25);
    assert.equal(res.record.wins, 16);
    assert.equal(res.record.draws, 7);
    assert.equal(res.record.losses, 2);
    assert.equal(res.record.goalsFor, 38);
    assert.equal(res.record.goalsAgainst, 11);
    // Four 2022 fixtures have "NA" goals — kept but excluded from stats.
    assert.equal(res.record.unavailableResults, 4);
  });

  it('Scenario: the same record restricted to the Brasileirao', () => {
    const res = teamStats(store, 'Corinthians', {
      season: 2022,
      venue: 'home',
      family: 'brasileirao',
    });
    assert.equal(res.record.matches, 15);
    assert.equal(res.record.wins, 10);
    assert.equal(res.record.draws, 4);
    assert.equal(res.record.losses, 1);
    assert.equal(res.record.goalsFor, 21);
    assert.equal(res.record.goalsAgainst, 7);
  });

  it('Scenario: records are internally consistent', () => {
    const res = teamStats(store, 'Palmeiras', { season: 2023 });
    const r = res.record;
    // Matches with unavailable ("NA") results are counted in `matches` but
    // excluded from wins/draws/losses.
    assert.equal(r.wins + r.draws + r.losses + r.unavailableResults, r.matches);
    assert.ok(r.goalsFor >= 0 && r.goalsAgainst >= 0);
    assert.equal(res.venue, 'all');
  });

  it('Scenario: home + away splits sum to the overall record', () => {
    const res = teamStats(store, 'Santos', { season: 2019 });
    assert.equal(res.home.matches + res.away.matches, res.record.matches);
    assert.equal(res.home.wins + res.away.wins, res.record.wins);
  });

  it('Scenario: unknown team returns a zeroed record, not an error', () => {
    const res = teamStats(store, 'Fake City FC');
    assert.equal(res.record.matches, 0);
    assert.equal(res.record.wins, 0);
  });
});

describe('Feature: team competitions', () => {
  const store = getStore();

  it('Scenario: Palmeiras appeared in three competitions', () => {
    const res = teamCompetitions(store, 'Palmeiras');
    assert.equal(res.totalMatches, 886);
    const labels = res.competitions.map((c) => c.family);
    assert.ok(labels.includes('brasileirao'));
    assert.ok(labels.includes('libertadores'));
    assert.ok(labels.includes('copa-do-brasil'));
    const br = res.competitions.find((c) => c.family === 'brasileirao');
    assert.equal(br?.matches, 733);
    for (const c of res.competitions) {
      // w+d+l may be below `matches` when some fixtures have "NA" results.
      assert.ok(c.wins + c.draws + c.losses <= c.matches);
      assert.ok(c.seasons.length > 0);
    }
    // The 8 missing Brasileirao results are the "NA"-goal fixtures.
    assert.equal(br?.matches - ((br?.wins ?? 0) + (br?.draws ?? 0) + (br?.losses ?? 0)), 8);
  });

  it('Scenario: a club with no match data returns no competitions', () => {
    const res = teamCompetitions(store, 'Fake City FC');
    assert.equal(res.totalMatches, 0);
    assert.equal(res.competitions.length, 0);
  });
});