/**
 * Feature: Competition Queries
 *
 * Standings computed from match results, season ranges, and promotion /
 * relegation derivation.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  competitionOverview,
  getStandings,
  participantsChange,
  seasonsOfCompetition,
} from '../src/queries/competitions.js';
import { getStore } from './helpers.js';

test('Scenario: Who won the 2019 Brasileirão? (spec example)', () => {
  const store = getStore();
  const table = getStandings(store, 'brasileirao', '2019');
  assert.ok(table);
  assert.equal(table.source, 'Brasileirao_Matches.csv');
  assert.equal(table.complete, true);
  assert.equal(table.rows.length, 20);
  const champion = table.rows[0]!;
  assert.equal(champion.team, 'Flamengo');
  assert.equal(champion.points, 90);
  assert.equal(champion.wins, 28);
  assert.equal(champion.draws, 6);
  assert.equal(champion.losses, 4);
  assert.equal(champion.goalsFor, 86);
  assert.equal(champion.goalsAgainst, 37);
  // The spec's example table: Palmeiras and Santos on 74 points next.
  const second = table.rows[1]!;
  const third = table.rows[2]!;
  assert.equal(second.points, 74);
  assert.equal(third.points, 74);
  assert.equal(third.team, 'Santos');
  assert.equal(third.wins, 22);
  assert.equal(third.draws, 8);
  assert.equal(third.losses, 8);
});

test('Scenario: Standings are consistent across sources covering the same season', () => {
  const store = getStore();
  const fromBra = getStandings(store, 'brasileirao', '2019', 'Brasileirao_Matches.csv');
  const fromNovo = getStandings(store, 'brasileirao', '2019', 'novo_campeonato_brasileiro.csv');
  assert.ok(fromBra && fromNovo);
  assert.equal(fromBra.rows[0]!.team, fromNovo.rows[0]!.team);
  assert.equal(fromBra.rows[0]!.points, fromNovo.rows[0]!.points);
});

test('Scenario: Standings for other seasons and sources', () => {
  const store = getStore();
  const t2012 = getStandings(store, 'brasileirao', '2012');
  assert.equal(t2012?.rows[0]?.team, 'Fluminense');
  assert.equal(t2012?.rows[0]?.points, 77);
  const t2022 = getStandings(store, 'brasileirao', '2022');
  assert.equal(t2022?.rows[0]?.team, 'Palmeiras');
  assert.equal(t2022?.rows[0]?.points, 74);
  // 2005 exists only in the historical file.
  const t2005 = getStandings(store, 'brasileirao', '2005');
  assert.equal(t2005?.source, 'novo_campeonato_brasileiro.csv');
  assert.equal(t2005?.rows.length, 22);
});

test('Scenario: Incomplete datasets are flagged, not silently presented as final', () => {
  const store = getStore();
  // The 2003 historical season has mixed match counts per team.
  const t2003 = getStandings(store, 'brasileirao', '2003');
  assert.ok(t2003);
  assert.equal(t2003.complete, false);
});

test('Scenario: Unknown season returns null', () => {
  const store = getStore();
  assert.equal(getStandings(store, 'brasileirao', '1999'), null);
  assert.equal(getStandings(store, 'copa_libertadores', '1999'), null);
});

test('Scenario: Season availability per competition', () => {
  const store = getStore();
  const braSeasons = seasonsOfCompetition(store, 'brasileirao');
  assert.ok(braSeasons.includes('2003'));
  assert.ok(braSeasons.includes('2022'));
  const libSeasons = seasonsOfCompetition(store, 'copa_libertadores');
  assert.ok(libSeasons.includes('2013'));
  assert.ok(!libSeasons.includes('NA'), 'unparseable seasons are dropped');
});

test('Scenario: Which teams were relegated after 2019? (spec example)', () => {
  const store = getStore();
  const change = participantsChange(store, 'brasileirao', '2019', '2020');
  assert.ok(change);
  assert.deepEqual(change.departed.sort(), ['Avaí', 'Chapecoense', 'Cruzeiro', 'Csa'].sort());
  assert.deepEqual(
    change.arrived.sort(),
    ['Atlético Goianiense', 'Coritiba', 'Red Bull Bragantino', 'Sport Recife'].sort(),
  );
});

test('Scenario: Promotion/relegation works across different source files', () => {
  const store = getStore();
  // 2011 comes from the historical file, 2012 from the dedicated file;
  // canonical team identity must still line the seasons up.
  const change = participantsChange(store, 'brasileirao', '2011', '2012');
  assert.ok(change);
  assert.notEqual(change.fromSource, change.toSource);
  assert.equal(change.departed.length, 4);
  assert.equal(change.arrived.length, 4);
  assert.ok(change.departed.includes('Ceará') || change.departed.includes('América-MG'));
});

test('Scenario: Competition overview lists every competition with sources', () => {
  const store = getStore();
  const overview = competitionOverview(store);
  const ids = overview.map((o) => o.competition);
  for (const id of ['brasileirao', 'copa_do_brasil', 'copa_libertadores', 'serie_b', 'serie_c']) {
    assert.ok(ids.includes(id), `${id} present`);
  }
  const serieB = overview.find((o) => o.competition === 'serie_b');
  assert.deepEqual(serieB?.sources, ['BR-Football-Dataset.csv']);
});
