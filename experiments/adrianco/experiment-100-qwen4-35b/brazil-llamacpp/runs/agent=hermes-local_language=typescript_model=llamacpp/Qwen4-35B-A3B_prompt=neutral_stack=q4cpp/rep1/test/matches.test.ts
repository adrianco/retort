/**
 * Feature: Match Queries
 *
 * BDD scenarios from the specification, exercised against the real datasets.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  competitionsOfTeam,
  headToHead,
  lastMeeting,
  searchMatches,
} from '../src/queries/matches.js';
import { teamMatchesQuery } from '../src/normalize.js';
import { getStore } from './helpers.js';

test('Scenario: Find matches between two teams', () => {
  // Given the match data is loaded
  const store = getStore();
  // When I search for matches between "Flamengo" and "Fluminense"
  const matches = searchMatches(store, { team: 'Flamengo', opponent: 'Fluminense', limit: 200 });
  // Then I should receive a list of matches
  assert.ok(matches.length > 0, 'expected Flamengo-Fluminense fixtures');
  // And each match should have date, scores, and competition
  for (const m of matches) {
    assert.ok(m.date !== null, 'match has a date');
    assert.ok(Number.isInteger(m.homeGoals) && Number.isInteger(m.awayGoals));
    assert.ok(m.competition);
    assert.ok(
      teamMatchesQuery(m.home, 'Flamengo') || teamMatchesQuery(m.away, 'Flamengo'),
      'one side is Flamengo',
    );
    assert.ok(
      teamMatchesQuery(m.home, 'Fluminense') || teamMatchesQuery(m.away, 'Fluminense'),
      'other side is Fluminense',
    );
  }
});

test('Scenario: Search by team with name variants finds the same club', () => {
  const store = getStore();
  const plain = searchMatches(store, { team: 'Palmeiras', season: '2019', limit: 0 });
  const withState = searchMatches(store, { team: 'Palmeiras-SP', season: '2019', limit: 0 });
  const spaced = searchMatches(store, { team: 'Palmeiras - SP', season: '2019', limit: 0 });
  assert.ok(plain.length > 0);
  assert.equal(plain.length, withState.length);
  assert.equal(plain.length, spaced.length);
  // All results really involve Palmeiras.
  for (const m of plain) {
    assert.ok(teamMatchesQuery(m.home, 'Palmeiras') || teamMatchesQuery(m.away, 'Palmeiras'));
  }
});

test('Scenario: Filter by competition and season', () => {
  const store = getStore();
  const cup = searchMatches(store, { competition: 'copa_do_brasil', season: '2019', limit: 0 });
  assert.ok(cup.length > 0);
  for (const m of cup) {
    assert.equal(m.competition, 'copa_do_brasil');
    assert.equal(m.season, '2019');
  }
});

test('Scenario: Filter by date range', () => {
  const store = getStore();
  const matches = searchMatches(store, {
    competition: 'brasileirao',
    dateFrom: '2019-06-01',
    dateTo: '2019-06-30',
    limit: 0,
  });
  assert.ok(matches.length > 0);
  for (const m of matches) {
    assert.ok(m.date !== null && m.date >= '2019-06-01' && m.date <= '2019-06-30');
  }
});

test('Scenario: Find all Copa do Brasil finals', () => {
  const store = getStore();
  // Round 8 is the two-legged final in this dataset.
  const finals = searchMatches(store, { competition: 'copa_do_brasil', round: '8', limit: 0 });
  assert.ok(finals.length > 0);
  for (const m of finals) {
    assert.equal(m.round, '8');
    assert.equal(m.competition, 'copa_do_brasil');
  }
  // Finals come in home/away pairs across seasons.
  const seasons = new Set(finals.map((m) => m.season));
  assert.ok(seasons.size >= 5, 'finals span multiple seasons');
});

test('Scenario: Libertadores stage filter', () => {
  const store = getStore();
  const finals = searchMatches(store, { competition: 'copa_libertadores', stage: 'final', limit: 0 });
  assert.ok(finals.length > 0);
  for (const m of finals) assert.equal(m.stage, 'final');
});

test('Scenario: Head-to-head summary is consistent with the match list', () => {
  const store = getStore();
  const h2h = headToHead(store, 'Flamengo', 'Fluminense');
  assert.equal(h2h.totalMatches, h2h.matches.length);
  assert.equal(h2h.teamAWins + h2h.teamBWins + h2h.draws, h2h.totalMatches);
  assert.ok(h2h.totalMatches > 10, 'Fla-Flu is a long-standing derby');
  // Every listed match is genuinely between the two clubs.
  for (const m of h2h.matches) {
    const hasFla = teamMatchesQuery(m.home, 'Flamengo') || teamMatchesQuery(m.away, 'Flamengo');
    const hasFlu = teamMatchesQuery(m.home, 'Fluminense') || teamMatchesQuery(m.away, 'Fluminense');
    assert.ok(hasFla && hasFlu);
    assert.notEqual(m.home.key, m.away.key);
  }
});

test('Scenario: Head-to-head does not double count the same fixture', () => {
  const store = getStore();
  const h2h = headToHead(store, 'Palmeiras', 'Santos');
  const keys = h2h.matches.map((m) =>
    [m.competition, m.season, m.home.key, m.away.key, m.homeGoals, m.awayGoals].join('|'),
  );
  assert.equal(new Set(keys).size, keys.length, 'no duplicate fixtures');
});

test('Scenario: Last meeting returns the most recent fixture', () => {
  const store = getStore();
  const last = lastMeeting(store, 'Flamengo', 'Corinthians');
  assert.ok(last);
  const all = headToHead(store, 'Flamengo', 'Corinthians').matches.filter((m) => m.date !== null);
  const maxDate = all.map((m) => m.date as string).sort().at(-1);
  assert.equal(last.date, maxDate);
});

test('Scenario: Team name variations do not leak across distinct clubs', () => {
  const store = getStore();
  // "Flamengo" (Rio) searches must not pick up "Flamengo - PI" cup matches.
  const matches = searchMatches(store, { team: 'Flamengo', limit: 0 });
  for (const m of matches) {
    assert.ok(teamMatchesQuery(m.home, 'Flamengo') || teamMatchesQuery(m.away, 'Flamengo'));
    assert.ok(!teamMatchesQuery(m.home, 'Flamengo-PI') || teamMatchesQuery(m.home, 'Flamengo'));
  }
  // And the PI club is reachable explicitly.
  const pi = searchMatches(store, { team: 'Flamengo-PI', limit: 0 });
  assert.ok(pi.length > 0, 'Flamengo-PI exists in the cup data');
  for (const m of pi) {
    assert.ok(teamMatchesQuery(m.home, 'Flamengo-PI') || teamMatchesQuery(m.away, 'Flamengo-PI'));
  }
});

test('Scenario: Which competitions has Palmeiras played in?', () => {
  const store = getStore();
  const comps = competitionsOfTeam(store, 'Palmeiras');
  assert.ok(comps.length >= 2);
  assert.ok(comps.some((c) => c.includes('Brasileirão')));
  assert.ok(comps.some((c) => c.includes('Copa do Brasil')));
});

test('Scenario: Cross-source search (2023 exists only in BR-Football)', () => {
  const store = getStore();
  const matches = searchMatches(store, { team: 'Palmeiras', season: '2023', limit: 0 });
  assert.ok(matches.length > 0);
  for (const m of matches) {
    assert.equal(m.season, '2023');
    assert.ok(teamMatchesQuery(m.home, 'Palmeiras') || teamMatchesQuery(m.away, 'Palmeiras'));
  }
});

test('Scenario: Unknown team yields an empty result, not an error', () => {
  const store = getStore();
  const matches = searchMatches(store, { team: 'Club Really Nonexistent FC', limit: 10 });
  assert.equal(matches.length, 0);
});
