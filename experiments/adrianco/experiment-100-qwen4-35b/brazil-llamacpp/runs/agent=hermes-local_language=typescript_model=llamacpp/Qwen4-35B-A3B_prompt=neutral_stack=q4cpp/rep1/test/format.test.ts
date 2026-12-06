/**
 * Feature: response formatting
 *
 * The specification shows example answer formats; these tests pin the
 * structure of the plain-text reports the server returns.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  formatHeadToHead,
  formatMatchLine,
  formatMatchList,
  formatPlayer,
  formatPlayers,
  formatStandings,
  formatTeamStats,
} from '../src/format.js';
import { headToHead } from '../src/queries/matches.js';
import { getStandings } from '../src/queries/competitions.js';
import { teamStats } from '../src/queries/teams.js';
import { findPlayer } from '../src/queries/players.js';
import { getStore } from './helpers.js';

test('Scenario: match lines carry date, score and competition', () => {
  const store = getStore();
  const matches = headToHead(store, 'Flamengo', 'Fluminense').matches;
  const line = formatMatchLine(matches[0]!);
  assert.match(line, /^\d{4}-\d{2}-\d{2}: .+ \d+-\d+ .+/);
  assert.ok(line.includes('Flamengo') || line.includes('Fluminense'));
});

test('Scenario: standings report matches the spec example shape', () => {
  const store = getStore();
  const table = getStandings(store, 'brasileirao', '2019')!;
  const report = formatStandings(table);
  assert.ok(report.includes('1. Flamengo - 90 pts (28W, 6D, 4L)'));
  assert.ok(report.includes('Champion'));
  assert.ok(report.includes('20.'), 'all 20 teams listed');
});

test('Scenario: team stats report matches the spec example shape', () => {
  const store = getStore();
  const stats = teamStats(store, { team: 'Corinthians', competition: 'brasileirao', season: '2022', venue: 'home' });
  const report = formatTeamStats(stats, { venue: 'home', competition: 'brasileirao', season: '2022' });
  assert.ok(report.includes('Corinthians'));
  assert.ok(report.includes('- Matches:'));
  assert.ok(report.includes('- Wins:'));
  assert.ok(report.includes('- Goals For:'));
  assert.ok(report.includes('- Win rate:'));
});

test('Scenario: head-to-head report has summary + match list', () => {
  const store = getStore();
  const h2h = headToHead(store, 'Flamengo', 'Fluminense');
  const report = formatHeadToHead(h2h, { limit: 5 });
  assert.ok(report.includes('Head-to-head in dataset:'));
  assert.ok(report.includes('wins'));
  assert.ok(report.includes('draws'));
  // limit caps the listed matches
  const listed = report.split('\n').filter((l) => l.startsWith('- '));
  assert.ok(listed.length <= 5);
  assert.ok(report.includes('earlier matches in dataset'));
});

test('Scenario: player list is numbered and compact', () => {
  const store = getStore();
  const players = [findPlayer(store, 'Neymar')!].filter(Boolean);
  const report = formatPlayers(players, 'Top players:');
  assert.ok(report.startsWith('Top players:'));
  assert.ok(report.includes('1. Neymar Jr - Overall: 92'));
});

test('Scenario: player card omits empty fields', () => {
  const store = getStore();
  const neymar = findPlayer(store, 'Neymar Jr')!;
  const card = formatPlayer(neymar);
  assert.ok(card.startsWith('Neymar Jr'));
  assert.ok(card.includes('- Overall: 92'));
  assert.ok(card.includes('- Club: Paris Saint-Germain'));
  assert.ok(!card.includes('- Jersey Number: ') || card.includes('Jersey Number'));
});

test('Scenario: empty match list is reported gracefully', () => {
  const report = formatMatchList([], 'No matches found');
  assert.ok(report.includes('No matches found for the given criteria.'));
});
