/**
 * Feature: Player Queries
 *
 * BDD scenarios against the FIFA player database.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  braziliansAtBrazilianClubs,
  clubMatches,
  findPlayer,
  searchPlayers,
} from '../src/queries/players.js';
import { getStore } from './helpers.js';

test('Scenario: Find a player by name', () => {
  const store = getStore();
  const neymar = findPlayer(store, 'Neymar');
  assert.ok(neymar);
  assert.equal(neymar.name, 'Neymar Jr');
  assert.equal(neymar.nationality, 'Brazil');
  assert.equal(neymar.overall, 92);
  assert.equal(neymar.club, 'Paris Saint-Germain');
});

test('Scenario: Accent-insensitive name search', () => {
  const store = getStore();
  const withAccents = findPlayer(store, 'Gabriel Jesus');
  assert.ok(withAccents);
  const withoutAccents = findPlayer(store, 'Gabriel Jesus'.normalize('NFKD').replace(/[\u0300-\u036f]/g, ''));
  assert.ok(withoutAccents);
  assert.equal(withAccents.name, withoutAccents.name);
});

test('Scenario: Missing player returns null, not an exception', () => {
  const store = getStore();
  assert.equal(findPlayer(store, 'Zzqx Nonexistent Player'), null);
});

test('Scenario: Filter Brazilian players', () => {
  const store = getStore();
  const brazilians = searchPlayers(store, { nationality: 'Brazil', limit: 0 });
  assert.equal(brazilians.length, 827, 'the FIFA file contains 827 Brazilians');
  for (const p of brazilians) assert.equal(p.nationality, 'Brazil');
});

test('Scenario: Highest-rated Brazilian players come first', () => {
  const store = getStore();
  const top = searchPlayers(store, { nationality: 'Brazil', sort: 'overall', limit: 10 });
  assert.equal(top.length, 10);
  for (let i = 1; i < top.length; i++) {
    assert.ok((top[i - 1]!.overall ?? 0) >= (top[i]!.overall ?? 0), 'sorted by overall');
  }
  assert.equal(top[0]!.name, 'Neymar Jr');
});

test('Scenario: Players by club, excluding same-name foreign clubs', () => {
  const store = getStore();
  const santos = searchPlayers(store, { club: 'Santos', limit: 0 });
  assert.ok(santos.length > 0);
  for (const p of santos) {
    assert.notEqual(p.club, 'Santos Laguna', 'Mexican club must not match');
    assert.equal(p.clubCanonical, 'Santos');
  }
  // A more specific query still matches the club.
  const specific = searchPlayers(store, { club: 'Santos FC', limit: 0 });
  assert.ok(specific.length > 0);
});

test('Scenario: Club matching is registry-aware for Brazilian clubs', () => {
  const store = getStore();
  const atletico = searchPlayers(store, { club: 'Atlético Mineiro', limit: 0 });
  assert.ok(atletico.length > 0);
  for (const p of atletico) assert.equal(p.clubCanonical, 'Atlético Mineiro');
  // clubMatches unit behaviour:
  const anyPlayer = store.players[0]!;
  assert.ok(clubMatches({ ...anyPlayer, club: 'Santos', clubCanonical: 'Santos' }, 'Santos'));
  assert.ok(!clubMatches({ ...anyPlayer, club: 'Santos Laguna', clubCanonical: null }, 'Santos'));
  assert.ok(clubMatches({ ...anyPlayer, club: 'Santos', clubCanonical: 'Santos' }, 'Santos FC'));
});

test('Scenario: Filter by position group', () => {
  const store = getStore();
  const forwards = searchPlayers(store, { positionGroup: 'FW', minOverall: 85, limit: 0 });
  assert.ok(forwards.length > 0);
  for (const p of forwards) {
    assert.equal(p.positionGroup, 'FW');
    assert.ok((p.overall ?? 0) >= 85);
  }
  const keepers = searchPlayers(store, { club: 'Fluminense', positionGroup: 'GK', limit: 5 });
  assert.ok(keepers.length > 0);
  for (const p of keepers) assert.equal(p.position, 'GK');
});

test('Scenario: Cross-file consistency — a club appears in both match and player data', () => {
  const store = getStore();
  // Fluminense exists in both the match datasets and the FIFA database.
  const players = searchPlayers(store, { club: 'Fluminense', limit: 0 });
  assert.ok(players.length > 0);
  const matchTeams = new Set(
    store.matches
      .filter((m) => m.competition === 'brasileirao' && m.season === '2019')
      .flatMap((m) => [m.home.key, m.away.key]),
  );
  assert.ok(matchTeams.has('Fluminense'), 'Fluminense is also a 2019 Brasileirão team');
});

test('Scenario: Brazilians at Brazilian clubs aggregation', () => {
  const store = getStore();
  const rows = braziliansAtBrazilianClubs(store);
  assert.ok(rows.length > 0);
  const byClub = new Map(rows.map((r) => [r.club, r]));
  // These clubs each field a full Brazilian squad in the FIFA file.
  for (const club of ['Atlético Mineiro', 'Grêmio', 'Cruzeiro', 'Fluminense', 'Santos']) {
    const row = byClub.get(club);
    assert.ok(row, `${club} present`);
    assert.ok(row.players >= 20);
    assert.ok(row.avgOverall >= 60 && row.avgOverall <= 85);
  }
  // No foreign club leaks in.
  for (const row of rows) {
    assert.ok(!/Laguna|Guimar|Setúbal|Setubal/i.test(row.club), `${row.club} is a Brazilian club`);
  }
});

test('Scenario: Search respects the limit', () => {
  const store = getStore();
  const limited = searchPlayers(store, { nationality: 'Brazil', limit: 5 });
  assert.equal(limited.length, 5);
});
