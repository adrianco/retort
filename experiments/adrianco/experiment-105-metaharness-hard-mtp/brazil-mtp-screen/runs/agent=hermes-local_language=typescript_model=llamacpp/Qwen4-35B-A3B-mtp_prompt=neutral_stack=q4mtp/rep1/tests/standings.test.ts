/**
 * Feature: league tables and relegation inference.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import { computeStandings, inferRelegation } from '../src/queries.ts';

describe('Feature: standings', () => {
  const store = getStore();

  it('Scenario: 2019 Brasileirao champion is Flamengo with 90 points', () => {
    const res = computeStandings(store, 'brasileirao', 2019);
    assert.equal(res.rows.length, 20);
    assert.ok(res.champion !== null);
    assert.equal(res.champion.teamKey, 'flamengo');
    assert.equal(res.champion.points, 90);
    assert.equal(res.champion.wins, 28);
    assert.equal(res.champion.draws, 6);
    assert.equal(res.champion.losses, 4);
    assert.equal(res.champion.goalsFor, 86);
    assert.equal(res.champion.goalsAgainst, 37);
  });

  it('Scenario: tie on points is broken by number of wins', () => {
    const res = computeStandings(store, 'brasileirao', 2019);
    const santos = res.rows.find((r) => r.teamKey === 'santos');
    const palmeiras = res.rows.find((r) => r.teamKey === 'palmeiras');
    assert.ok(santos && palmeiras);
    assert.equal(santos.points, 74);
    assert.equal(palmeiras.points, 74);
    assert.ok(santos.wins > palmeiras.wins, 'Santos should rank above Palmeiras on wins');
    assert.ok(santos.rank < palmeiras.rank);
  });

  it('Scenario: every row is internally consistent', () => {
    const res = computeStandings(store, 'brasileirao', 2019);
    for (const r of res.rows) {
      assert.equal(r.wins + r.draws + r.losses, r.played);
      assert.equal(r.points, 3 * r.wins + r.draws);
      assert.equal(r.goalDifference, r.goalsFor - r.goalsAgainst);
    }
  });

  it('Scenario: 2022 champion is Palmeiras', () => {
    const res = computeStandings(store, 'brasileirao', 2022);
    assert.ok(res.champion !== null);
    assert.equal(res.champion.teamKey, 'palmeiras');
    assert.equal(res.champion.points, 66);
  });

  it('Scenario: 2003 table has 24 clubs and flags mixed divisions', () => {
    const res = computeStandings(store, 'brasileirao', 2003);
    assert.equal(res.rows.length, 24);
    assert.ok(res.champion !== null);
    assert.equal(res.champion.teamKey, 'cruzeiro');
    assert.equal(res.champion.points, 100);
    assert.ok(res.notes.some((n) => n.toLowerCase().includes('division')));
  });

  it('Scenario: a season with no data returns an empty table', () => {
    const res = computeStandings(store, 'brasileirao', 1999);
    assert.equal(res.rows.length, 0);
    assert.equal(res.champion, null);
  });
});

describe('Feature: relegation inference', () => {
  const store = getStore();

  it('Scenario: 2019 bottom four missing from 2020 are inferred as relegated', () => {
    const res = inferRelegation(store, 'brasileirao', 2019);
    const keys = res.relegated.map((r) => r.teamKey).sort();
    assert.deepEqual(keys, ['avai', 'chapecoense', 'cruzeiro', 'csa']);
    assert.equal(res.bottom.length, 4);
    // The note must be explicit that this is an inference, not official data.
    assert.match(res.note, /infer/i);
  });

  it('Scenario: relegation for the last season in the data is not fabricated', () => {
    const res = inferRelegation(store, 'brasileirao', 2023);
    assert.equal(res.relegated.length, 0);
  });
});