/**
 * Feature: player queries against the FIFA extract, including graceful
 * handling of clubs that exist in match data but not in the FIFA file.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import {
  emptyClubMessage,
  findPlayersByName,
  playerStats,
  searchPlayers,
} from '../src/queries.ts';

describe('Feature: player search', () => {
  const store = getStore();

  it('Scenario: nationality filter finds all Brazilian players', () => {
    const res = searchPlayers(store, { nationality: 'Brazil', limit: 1 });
    assert.equal(res.total, 827);
  });

  it('Scenario: name search finds Neymar Jr with his ratings', () => {
    const res = searchPlayers(store, { name: 'Neymar', sortBy: 'overall', limit: 5 });
    assert.ok(res.total >= 1);
    const neymar = res.players.find((p) => p.name === 'Neymar Jr');
    assert.ok(neymar);
    assert.equal(neymar?.overall, 92);
    assert.equal(neymar?.club, 'Paris Saint-Germain');
    assert.equal(neymar?.nationality, 'Brazil');
  });

  it('Scenario: club filter finds the Brazilian clubs present in the FIFA extract', () => {
    const cruzeiro = searchPlayers(store, { club: 'Cruzeiro', limit: 100 });
    assert.equal(cruzeiro.total, 20);
    for (const p of cruzeiro.players) {
      assert.equal(p.clubKey, 'cruzeiro');
    }
  });

  it('Scenario: a match-data club missing from FIFA yields a helpful message', () => {
    const res = searchPlayers(store, { club: 'Flamengo', limit: 10 });
    assert.equal(res.total, 0);
    const msg = emptyClubMessage(store, 'Flamengo');
    assert.match(msg, /FIFA/i);
    // Flamengo IS in the match data — the message must say so, not claim ignorance.
    assert.match(msg, /match data/i);
    assert.match(msg, /Cruzeiro/); // lists clubs that ARE available
  });

  it('Scenario: a completely unknown club yields the generic message', () => {
    const res = searchPlayers(store, { club: 'Nonexistent Utd', limit: 10 });
    assert.equal(res.total, 0);
    const msg = emptyClubMessage(store, 'Nonexistent Utd');
    assert.match(msg, /Nonexistent Utd/);
    assert.doesNotMatch(msg, /match data/i);
  });

  it('Scenario: position family filter', () => {
    const res = searchPlayers(store, { club: 'Santos', positionFamily: 'FW', limit: 50 });
    assert.equal(res.total, 3);
    for (const p of res.players) {
      assert.equal(p.positionFamily, 'FW');
    }
  });

  it('Scenario: rating thresholds', () => {
    const res = searchPlayers(store, {
      nationality: 'Brazil',
      minOverall: 88,
      limit: 50,
    });
    assert.equal(res.total, 5);
    const names = res.players.map((p) => p.name).sort();
    assert.deepEqual(names, ['Casemiro', 'Coutinho', 'Marcelo', 'Neymar Jr', 'Thiago Silva']);
  });

  it('Scenario: exact-name lookup', () => {
    assert.equal(findPlayersByName(store, 'Neymar Jr').length, 1);
    assert.equal(findPlayersByName(store, 'Definitely Not A Player').length, 0);
  });
});

describe('Feature: player statistics', () => {
  const store = getStore();

  it('Scenario: aggregate stats over the whole FIFA extract', () => {
    const res = playerStats(store, {});
    assert.equal(res.count, 18207);
    assert.ok(res.avgOverall > 60 && res.avgOverall < 70);
    assert.ok(res.byNationality.length > 100);
  });

  it('Scenario: Brazilian players at Brazilian clubs', () => {
    const res = playerStats(store, { nationality: 'Brazil', brazilianClubOnly: true });
    assert.equal(res.count, 275);
    const cruzeiro = res.byClub.find((c) => c.clubKey === 'cruzeiro');
    assert.ok(cruzeiro);
    assert.equal(cruzeiro?.count, 20);
    // The name-collision caveat must be surfaced.
    assert.ok(res.note !== null && /River Plate/i.test(res.note));
  });

  it('Scenario: club stats group players and show the top player', () => {
    const res = playerStats(store, { club: 'Cruzeiro' });
    assert.equal(res.count, 20);
    assert.equal(res.byClub.length, 1);
    assert.ok(res.top.length > 0);
    assert.ok((res.top[0]?.overall ?? 0) >= (res.top[res.top.length - 1]?.overall ?? 0));
  });
});