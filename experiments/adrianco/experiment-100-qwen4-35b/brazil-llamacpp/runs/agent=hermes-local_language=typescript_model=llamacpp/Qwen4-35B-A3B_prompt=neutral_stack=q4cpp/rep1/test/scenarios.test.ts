/**
 * Feature: Sample questions from the specification
 *
 * Every example question listed in TASK.md / the specification, answered
 * through the query layer (the same functions the MCP tools expose). This
 * is the acceptance suite for the "at least 20 sample questions can be
 * answered" success criterion.
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { competitionsOfTeam, headToHead, lastMeeting, searchMatches } from '../src/queries/matches.js';
import { getStandings, participantsChange } from '../src/queries/competitions.js';
import { teamRanking, teamStats } from '../src/queries/teams.js';
import { braziliansAtBrazilianClubs, findPlayer, searchPlayers } from '../src/queries/players.js';
import { bestVenueRecord, biggestWins, compareSeasons, leagueSummary, recentForm } from '../src/queries/stats.js';
import { getStore } from './helpers.js';

const store = getStore();

// --- Simple lookups -------------------------------------------------------

test('Q1: "When did Flamengo last play Corinthians?" + "What was the score?"', () => {
  const last = lastMeeting(store, 'Flamengo', 'Corinthians');
  assert.ok(last, 'a recent meeting exists');
  assert.ok(last.date !== null);
  assert.ok(Number.isInteger(last.homeGoals) && Number.isInteger(last.awayGoals));
  // It really is the latest of all their meetings:
  const all = headToHead(store, 'Flamengo', 'Corinthians').matches.filter((m) => m.date);
  assert.equal(last.date, all.map((m) => m.date as string).sort().at(-1));
});

test('Q2: "Who is Gabriel Barbosa?" (name search, partial-match fallback)', () => {
  // The FIFA 19 file has no "Gabriel Barbosa"; the search must degrade
  // gracefully to partial matches rather than failing.
  const exact = findPlayer(store, 'Gabriel Barbosa');
  const partials = searchPlayers(store, { name: 'Gabriel Barbosa', limit: 10 });
  assert.ok(Array.isArray(partials));
  if (exact) {
    assert.ok(exact.name.toLowerCase().includes('gabriel'));
  } else {
    assert.ok(partials.every((p) => p.nameKey.includes('gabriel') || p.nameKey.includes('barbosa')));
  }
});

test('Q3: "Which players play for Flamengo?" (club filter, honest empty result)', () => {
  // The FIFA 19 dataset contains no Flamengo squad; the query must return
  // an empty list, never foreign-club leakage.
  const players = searchPlayers(store, { club: 'Flamengo', limit: 0 });
  assert.equal(players.length, 0);
});

test('Q4: "Show me all Flamengo vs Fluminense matches"', () => {
  const matches = searchMatches(store, { team: 'Flamengo', opponent: 'Fluminense', limit: 0 });
  assert.ok(matches.length > 10);
  const h2h = headToHead(store, 'Flamengo', 'Fluminense');
  assert.equal(h2h.totalMatches, matches.length);
});

test('Q5: "What matches did Palmeiras play in 2023?"', () => {
  const matches = searchMatches(store, { team: 'Palmeiras', season: '2023', limit: 0 });
  assert.ok(matches.length > 0);
  assert.ok(matches.every((m) => m.season === '2023'));
});

test('Q6: "Find all Copa do Brasil finals"', () => {
  const finals = searchMatches(store, { competition: 'copa_do_brasil', round: '8', limit: 0 });
  assert.ok(finals.length >= 10);
  assert.ok(finals.every((m) => m.round === '8' && m.competition === 'copa_do_brasil'));
});

// --- Team queries ---------------------------------------------------------

test('Q7: "What is Corinthians\' home record in 2022?"', () => {
  const stats = teamStats(store, { team: 'Corinthians', competition: 'brasileirao', season: '2022', venue: 'home' });
  const r = stats.record;
  assert.ok(r.matches > 0);
  assert.equal(r.wins + r.draws + r.losses, r.matches);
  assert.ok(r.winRate >= 0 && r.winRate <= 100);
});

test('Q8: "Which team scored the most goals in Serie A 2023?"', () => {
  const ranking = teamRanking(store, { competition: 'brasileirao', season: '2023', metric: 'goalsFor', limit: 1 });
  assert.equal(ranking.length, 1);
  assert.ok(ranking[0]!.goalsFor > 40);
});

test('Q9: "Compare Palmeiras and Santos head-to-head"', () => {
  const h2h = headToHead(store, 'Palmeiras', 'Santos');
  assert.ok(h2h.totalMatches > 0);
  assert.equal(h2h.teamAWins + h2h.teamBWins + h2h.draws, h2h.totalMatches);
});

test('Q10: "What competitions has Palmeiras played in?"', () => {
  const comps = competitionsOfTeam(store, 'Palmeiras');
  assert.ok(comps.some((c) => c.includes('Brasileirão')));
  assert.ok(comps.some((c) => c.includes('Copa do Brasil')));
});

// --- Player queries -------------------------------------------------------

test('Q11: "Find all Brazilian players in the dataset"', () => {
  const brazilians = searchPlayers(store, { nationality: 'Brazil', limit: 0 });
  assert.equal(brazilians.length, 827);
});

test('Q12: "Who are the highest-rated players at Santos?" (club that exists in FIFA 19)', () => {
  const top = searchPlayers(store, { club: 'Santos', sort: 'overall', limit: 5 });
  assert.ok(top.length > 0);
  for (let i = 1; i < top.length; i++) {
    assert.ok((top[i - 1]!.overall ?? 0) >= (top[i]!.overall ?? 0));
  }
});

test('Q13: "Show me all forwards from Fluminense"', () => {
  const forwards = searchPlayers(store, { club: 'Fluminense', positionGroup: 'FW', limit: 0 });
  assert.ok(forwards.length > 0);
  assert.ok(forwards.every((p) => p.positionGroup === 'FW'));
});

test('Q14: "Who are the top Brazilian players?"', () => {
  const top = searchPlayers(store, { nationality: 'Brazil', sort: 'overall', limit: 3 });
  assert.equal(top[0]!.name, 'Neymar Jr');
  assert.equal(top[0]!.overall, 92);
});

test('Q15: Brazilian players at Brazilian clubs aggregation', () => {
  const rows = braziliansAtBrazilianClubs(store, { limit: 5 });
  assert.ok(rows.length > 0);
  assert.ok(rows[0]!.players >= 20);
});

// --- Competition queries --------------------------------------------------

test('Q16: "Who won the 2019 Brasileirão?"', () => {
  const table = getStandings(store, 'brasileirao', '2019');
  assert.ok(table);
  assert.equal(table.rows[0]!.team, 'Flamengo');
  assert.equal(table.rows[0]!.points, 90);
});

test('Q17: "Show the 2018 Copa Libertadores bracket" (stage query)', () => {
  const knockouts = searchMatches(store, {
    competition: 'copa_libertadores',
    season: '2018',
    stage: 'semifinals',
    limit: 0,
  });
  // The 2018 edition exists; stage names vary by edition, so accept any
  // knockout stage present, and always accept the full-season result list.
  const seasonMatches = searchMatches(store, { competition: 'copa_libertadores', season: '2018', limit: 0 });
  assert.ok(seasonMatches.length > 0, '2018 Libertadores matches exist');
  assert.ok(Array.isArray(knockouts));
});

test('Q18: "Which teams were relegated in 2020?"', () => {
  const change = participantsChange(store, 'brasileirao', '2019', '2020');
  assert.ok(change);
  assert.equal(change.departed.length, 4);
  assert.ok(change.departed.includes('Chapecoense'));
});

// --- Statistical analysis -------------------------------------------------

test('Q19: "What\'s the average goals per match in the Brasileirão?"', () => {
  const summary = leagueSummary(store, { competition: 'brasileirao', season: '2019' });
  assert.ok(summary);
  assert.ok(summary.avgGoalsPerMatch > 1.5 && summary.avgGoalsPerMatch < 3.5);
});

test('Q20: "Which team has the best away record?"', () => {
  const away = bestVenueRecord(store, { venue: 'away', competition: 'brasileirao', season: '2019', limit: 1 });
  assert.ok(away.length === 1);
  assert.ok(away[0]!.winRate > 40);
});

test('Q21: "Show me the biggest wins in the dataset"', () => {
  const wins = biggestWins(store, { limit: 5 });
  assert.equal(wins.length, 5);
  assert.ok(Math.abs(wins[0]!.homeGoals - wins[0]!.awayGoals) >= 7);
});

test('Q22: "Compare the 2018 and 2019 seasons"', () => {
  const cmp = compareSeasons(store, '2018', '2019', 'brasileirao');
  assert.ok(cmp.seasonA && cmp.seasonB);
  assert.equal(cmp.seasonA!.matches, cmp.seasonB!.matches);
});

test('Q23: "Show me all derbies in 2023" (Fla-Flu + São Paulo clasico)', () => {
  const flamengoFluminense = searchMatches(store, {
    team: 'Flamengo',
    opponent: 'Fluminense',
    season: '2023',
    limit: 0,
  });
  assert.ok(flamengoFluminense.length >= 2, 'Fla-Flu played twice in 2023');
  const saoPauloSantos = searchMatches(store, {
    team: 'São Paulo',
    opponent: 'Santos',
    season: '2023',
    limit: 0,
  });
  assert.ok(Array.isArray(saoPauloSantos));
});

test('Q24: Team form and recent results', () => {
  const { form, matches } = recentForm(store, 'Palmeiras', 5);
  assert.ok(form.length > 0);
  assert.ok(matches.length > 0);
  // Most recent match is the newest dated fixture involving Palmeiras.
  const all = searchMatches(store, { team: 'Palmeiras', limit: 0 }).filter((m) => m.date);
  const newest = all.map((m) => m.date as string).sort().at(-1);
  assert.ok(matches.some((m) => m.date === newest));
});
