/**
 * Query-engine tests covering the five required capability categories from
 * the spec: match queries, team queries, player queries, competition queries
 * and statistical analysis.
 */

import { beforeAll, describe, expect, it } from 'vitest';
import { loadDataStore, type DataStore } from '../src/datastore.js';
import {
  biggestWins,
  clubPlayerSummary,
  competitionsForTeam,
  derbyMatches,
  headToHead,
  leagueStats,
  resolveTeam,
  searchMatches,
  searchPlayers,
  standings,
  teamRankings,
  teamStats,
  venueRecords,
} from '../src/queries.js';

let store: DataStore;

beforeAll(() => {
  store = loadDataStore();
}, 30_000);

describe('Feature: Match queries', () => {
  it('Scenario: find matches by team (any spelling)', () => {
    const r = searchMatches(store, { team: 'Flamengo-RJ', season: 2019, competitionId: 'brasileirao-serie-a', limit: 50 });
    expect(r.totalMatched).toBe(38);
    expect(r.matches.every((m) => m.homeTeamKey === 'flamengo' || m.awayTeamKey === 'flamengo')).toBe(true);
  });

  it('Scenario: find matches by home team only', () => {
    const r = searchMatches(store, { homeTeam: 'Corinthians', season: 2019, competitionId: 'brasileirao-serie-a', limit: 50 });
    expect(r.totalMatched).toBe(19);
    expect(r.matches.every((m) => m.homeTeamKey === 'corinthians')).toBe(true);
  });

  it('Scenario: find matches by date range', () => {
    const r = searchMatches(store, { competitionId: 'brasileirao-serie-a', dateFrom: '2019-01-01', dateTo: '2019-06-30', limit: 500 });
    expect(r.totalMatched).toBeGreaterThan(50);
    expect(r.matches.every((m) => m.date !== null && m.date >= '2019-01-01' && m.date <= '2019-06-30')).toBe(true);
  });

  it('Scenario: find matches by competition and season', () => {
    const r = searchMatches(store, { competitionId: 'copa-libertadores', season: 2019, limit: 500 });
    expect(r.totalMatched).toBeGreaterThan(80);
    expect(r.matches.every((m) => m.competitionId === 'copa-libertadores' && m.season === 2019)).toBe(true);
  });

  it('Scenario: limit produces a note about remaining matches', () => {
    const r = searchMatches(store, { team: 'Flamengo', limit: 5 });
    expect(r.returned).toBe(5);
    expect(r.note).toContain('more matches');
  });

  it('Scenario: asc order returns oldest first', () => {
    const r = searchMatches(store, { competitionId: 'brasileirao-serie-a', season: 2019, order: 'asc', limit: 5 });
    const dates = r.matches.map((m) => m.date as string);
    expect(dates).toEqual([...dates].sort());
  });
});

describe('Feature: Team queries', () => {
  it('Scenario: head-to-head between two teams', () => {
    const h2h = headToHead(store, 'Flamengo', 'Fluminense');
    if ('error' in h2h) throw new Error(h2h.error);
    expect(h2h.totalMatches).toBeGreaterThan(30);
    expect(h2h.aWins + h2h.bWins + h2h.draws).toBeLessThanOrEqual(h2h.totalMatches);
    expect(h2h.matches[0]!.date !== null).toBe(true);
    // Symmetric: swapping team order swaps the counts.
    const rev = headToHead(store, 'Fluminense', 'Flamengo');
    if ('error' in rev) throw new Error(rev.error);
    expect(rev.aWins).toBe(h2h.bWins);
    expect(rev.bWins).toBe(h2h.aWins);
    expect(rev.draws).toBe(h2h.draws);
  });

  it('Scenario: head-to-head restricted to a competition', () => {
    const h2h = headToHead(store, 'Flamengo', 'Fluminense', { competitionId: 'copa-do-brasil' });
    if ('error' in h2h) throw new Error(h2h.error);
    expect(h2h.matches.every((m) => m.competitionId === 'copa-do-brasil')).toBe(true);
  });

  it('Scenario: team statistics with venue and season filters', () => {
    const stats = teamStats(store, 'Corinthians', { season: 2022, venue: 'home' });
    if ('error' in stats) throw new Error(stats.error);
    expect(stats.team).toBe('Corinthians');
    expect(stats.record.played).toBeGreaterThan(10);
    expect(stats.record.played).toBe(stats.home.played); // venue=home scoped
    expect(stats.record.wins + stats.record.draws + stats.record.losses).toBe(stats.record.played);
    expect(stats.record.points).toBe(stats.record.wins * 3 + stats.record.draws);
  });

  it('Scenario: team statistics broken down by competition', () => {
    const stats = teamStats(store, 'Palmeiras', { season: 2020 });
    if ('error' in stats) throw new Error(stats.error);
    const comps = stats.byCompetition.map((c) => c.competition);
    expect(comps.length).toBeGreaterThanOrEqual(1);
    expect(stats.form.length).toBeGreaterThan(0);
    expect(['W', 'D', 'L']).toContain(stats.form[0]!.result);
  });

  it('Scenario: competitions a team played in', () => {
    const comps = competitionsForTeam(store, 'Palmeiras');
    if ('error' in comps) throw new Error(comps.error);
    const names = comps.competitions.map((c) => c.competition);
    expect(names).toContain('Brasileirão Série A');
    expect(names).toContain('Copa do Brasil');
    expect(names).toContain('Copa Libertadores');
  });

  it('Scenario: unknown team returns an error, not a crash', () => {
    const stats = teamStats(store, 'Club Nothing FC');
    expect('error' in stats).toBe(true);
    const h2h = headToHead(store, 'Flamengo', 'Club Nothing FC');
    expect('error' in h2h).toBe(true);
  });
});

describe('Feature: Player queries', () => {
  it('Scenario: search by name', () => {
    const r = searchPlayers(store, { name: 'Neymar' });
    expect(r.totalMatched).toBeGreaterThan(0);
    expect(r.players[0]!.name).toContain('Neymar');
    expect(r.players[0]!.overall).toBe(92);
  });

  it('Scenario: filter by nationality (Brazilian players)', () => {
    const r = searchPlayers(store, { nationality: 'Brazilian', limit: 500 });
    expect(r.totalMatched).toBe(827);
    expect(r.players.every((p) => p.nationality === 'Brazil')).toBe(true);
    expect(r.players[0]!.overall).toBeGreaterThanOrEqual(r.players[r.players.length - 1]!.overall ?? 0);
  });

  it('Scenario: filter by club (Brazilian club in FIFA data)', () => {
    const r = searchPlayers(store, { club: 'Grêmio', limit: 100 });
    expect(r.totalMatched).toBe(20);
    expect(r.players.every((p) => p.clubKey === 'gremio')).toBe(true);
  });

  it('Scenario: filter by position group', () => {
    const r = searchPlayers(store, { nationality: 'Brazil', position: 'Forward', limit: 500 });
    expect(r.totalMatched).toBeGreaterThan(50);
    expect(r.players.every((p) => p.positionGroup === 'Forward')).toBe(true);
  });

  it('Scenario: rating filters and sorting', () => {
    const r = searchPlayers(store, { minOverall: 90, limit: 50 });
    expect(r.totalMatched).toBeGreaterThan(5);
    expect(r.players.every((p) => (p.overall ?? 0) >= 90)).toBe(true);
    const overalls = r.players.map((p) => p.overall ?? 0);
    expect(overalls).toEqual([...overalls].sort((a, b) => b - a));
  });

  it('Scenario: players per club summary, Brazilian clubs only', () => {
    const rows = clubPlayerSummary(store, { nationality: 'Brazil', brazilianClubsOnly: true, limit: 100 });
    expect(rows.length).toBeGreaterThan(5);
    const keys = rows.map((r) => r.clubKey);
    expect(keys).toContain('gremio');
    expect(keys).not.toContain('paris saint germain');
    expect(rows.every((r) => r.avgOverall > 0)).toBe(true);
  });
});

describe('Feature: Competition queries', () => {
  it('Scenario: standings calculated from match results', () => {
    const st = standings(store, 2019, 'brasileirao-serie-a');
    if ('error' in st) throw new Error(st.error);
    expect(st.table).toHaveLength(20);
    expect(st.champion).toBe('Flamengo');
    expect(st.table[0]!.points).toBe(90);
    expect(st.table[0]!.played).toBe(38);
    // Points must be monotonically non-increasing down the table.
    for (let i = 1; i < st.table.length; i += 1) {
      expect(st.table[i]!.points).toBeLessThanOrEqual(st.table[i - 1]!.points);
    }
    // Total points consistency: sum of points across teams = 3*wins + 2*draws... (sanity)
    const totalPlayed = st.table.reduce((a, r) => a + r.played, 0);
    expect(totalPlayed).toBe(760); // 380 matches x 2 teams
  });

  it('Scenario: relegation zone marking', () => {
    const st = standings(store, 2020, 'brasileirao-serie-a', { markRelegation: true });
    if ('error' in st) throw new Error(st.error);
    expect(st.relegationZone).toHaveLength(4);
    expect(st.relegationZone).toContain(st.table[st.table.length - 1]!.team);
  });

  it('Scenario: team rankings by metric', () => {
    const rk = teamRankings(store, 'brasileirao-serie-a', 2019, 'goalsFor', 5);
    if ('error' in rk) throw new Error(rk.error);
    expect(rk.rows).toHaveLength(5);
    expect(rk.rows[0]!.rank).toBe(1);
    expect(rk.rows[0]!.value).toBeGreaterThanOrEqual(rk.rows[4]!.value);
  });

  it('Scenario: standings for an unknown season reports an error', () => {
    const st = standings(store, 1995, 'brasileirao-serie-a');
    expect('error' in st).toBe(true);
  });
});

describe('Feature: Statistical analysis', () => {
  it('Scenario: league-wide aggregate statistics', () => {
    const stats = leagueStats(store, { competitionId: 'brasileirao-serie-a' });
    expect(stats.matches).toBeGreaterThan(6000);
    expect(stats.avgGoalsPerMatch).toBeGreaterThan(2);
    expect(stats.avgGoalsPerMatch).toBeLessThan(3);
    expect(stats.homeWins + stats.draws + stats.awayWins).toBe(stats.matchesWithScore);
    expect(stats.homeWinRate + stats.drawRate + stats.awayWinRate).toBeCloseTo(1, 5);
    expect(stats.highestScoringMatch).not.toBeNull();
  });

  it('Scenario: biggest wins sorted by margin', () => {
    const wins = biggestWins(store, { limit: 10 });
    expect(wins).toHaveLength(10);
    for (let i = 1; i < wins.length; i += 1) {
      expect(wins[i]!.margin).toBeLessThanOrEqual(wins[i - 1]!.margin);
    }
    expect(wins[0]!.margin).toBeGreaterThanOrEqual(6);
  });

  it('Scenario: best away records ranked by win rate', () => {
    const rows = venueRecords(store, 'away', { minPlayed: 50, limit: 10 });
    expect(rows).toHaveLength(10);
    for (let i = 1; i < rows.length; i += 1) {
      expect(rows[i]!.record.winRate).toBeLessThanOrEqual(rows[i - 1]!.record.winRate);
    }
  });

  it('Scenario: derby matches between traditional rivals', () => {
    const derbies = derbyMatches(store, { season: 2019, limit: 5 });
    const names = derbies.map((d) => d.derby);
    expect(names).toContain('Fla-Flu');
    expect(names).toContain('Grenal');
    const grenal = derbies.find((d) => d.derby === 'Grenal')!;
    expect(grenal.matches.length).toBeGreaterThanOrEqual(2);
    expect(grenal.matches.every((m) => m.season === 2019)).toBe(true);
  });
});

describe('Feature: Team resolution', () => {
  it('Scenario: various spellings resolve to the same canonical key', () => {
    for (const spelling of ['Flamengo', 'Flamengo-RJ', 'CR Flamengo', 'flamengo', 'Flamengo FC']) {
      const res = resolveTeam(store, spelling);
      expect(res?.key, spelling).toBe('flamengo');
    }
  });

  it('Scenario: suggestions offered for unknown teams', () => {
    const res = resolveTeam(store, 'Fla');
    expect(res).not.toBeNull();
    // "Fla" is not a canonical key; suggestions should point at real teams.
    if (res && !store.matchesByTeam.has(res.key)) {
      expect(res.suggestions.length).toBeGreaterThan(0);
    }
  });
});