/**
 * Statistical analysis: league averages, home/away splits, biggest wins,
 * season comparisons.
 *
 * League-level aggregates use the single best source for the slice (same
 * rule as standings) so a season is never a Frankenstein of partial
 * datasets. All-competition views de-duplicate exact fixtures instead.
 */

import { teamMatchesQuery } from '../normalize.js';
import { dedupeMatches, resolveBestSource } from '../store.js';
import type { DataStore } from '../store.js';
import type { Match } from '../types.js';
import { COMPETITION_LABELS } from '../types.js';
import { teamRanking } from './teams.js';

export interface LeagueSummary {
  competition: string;
  season: string | null;
  source: string;
  matches: number;
  goals: number;
  avgGoalsPerMatch: number;
  homeWins: number;
  awayWins: number;
  draws: number;
  homeWinRate: number;
  homeGoalsAvg: number;
  awayGoalsAvg: number;
}

/** Scoped match list for an aggregate query (single coherent source). */
function scopedMatches(
  store: DataStore,
  competition?: string,
  season?: string,
  source?: string,
): Match[] {
  const chosen = source ?? resolveBestSource(store.matches, competition ?? null, season ?? null);
  let matches = store.matches;
  if (chosen) matches = matches.filter((m) => m.source === chosen);
  if (competition) matches = matches.filter((m) => m.competition === competition);
  if (season) matches = matches.filter((m) => m.season === season);
  return matches;
}

/** Averages and home/away splits for one competition (optionally one season). */
export function leagueSummary(
  store: DataStore,
  opts: { competition?: string; season?: string; source?: string } = {},
): LeagueSummary | null {
  const matches = scopedMatches(store, opts.competition, opts.season, opts.source);
  if (matches.length === 0) return null;
  let goals = 0;
  let homeWins = 0;
  let awayWins = 0;
  let draws = 0;
  let homeGoals = 0;
  let awayGoals = 0;
  for (const m of matches) {
    goals += m.homeGoals + m.awayGoals;
    homeGoals += m.homeGoals;
    awayGoals += m.awayGoals;
    if (m.winner === 'home') homeWins += 1;
    else if (m.winner === 'away') awayWins += 1;
    else draws += 1;
  }
  const n = matches.length;
  return {
    competition: opts.competition ?? 'all',
    season: opts.season ?? null,
    source: [...new Set(matches.map((m) => m.source))].join(', '),
    matches: n,
    goals,
    avgGoalsPerMatch: Math.round((goals / n) * 100) / 100,
    homeWins,
    awayWins,
    draws,
    homeWinRate: Math.round((homeWins / n) * 1000) / 10,
    homeGoalsAvg: Math.round((homeGoals / n) * 100) / 100,
    awayGoalsAvg: Math.round((awayGoals / n) * 100) / 100,
  };
}

/** The most lopsided results in the (filtered) dataset. */
export function biggestWins(
  store: DataStore,
  opts: { competition?: string; season?: string; source?: string; limit?: number } = {},
): Match[] {
  const limit = opts.limit ?? 10;
  const matches = dedupeMatches(scopedMatches(store, opts.competition, opts.season, opts.source));
  const scored = matches
    .map((m) => ({ m, margin: Math.abs(m.homeGoals - m.awayGoals), total: m.homeGoals + m.awayGoals }))
    .sort((a, b) => b.margin - a.margin || b.total - a.total);
  return scored.slice(0, limit).map((s) => s.m);
}

/** Highest-scoring matches (most goals), for "which teams scored the most". */
export function highestScoringMatches(
  store: DataStore,
  opts: { competition?: string; season?: string; source?: string; limit?: number } = {},
): Match[] {
  const limit = opts.limit ?? 10;
  const matches = dedupeMatches(scopedMatches(store, opts.competition, opts.season, opts.source));
  return [...matches]
    .sort((a, b) => b.homeGoals + b.awayGoals - (a.homeGoals + a.awayGoals))
    .slice(0, limit);
}

export interface SeasonComparison {
  seasonA: LeagueSummary | null;
  seasonB: LeagueSummary | null;
  competition: string;
}

/** Compare two seasons of one competition (or all competitions). */
export function compareSeasons(
  store: DataStore,
  seasonA: string,
  seasonB: string,
  competition?: string,
): SeasonComparison {
  return {
    seasonA: leagueSummary(store, { competition, season: seasonA }),
    seasonB: leagueSummary(store, { competition, season: seasonB }),
    competition: competition ?? 'all',
  };
}

/**
 * Teams with the best record at a venue ('home' | 'away') within a slice.
 * Returns the full ranking; callers can take the top row.
 */
export function bestVenueRecord(
  store: DataStore,
  opts: { venue: 'home' | 'away'; competition?: string; season?: string; source?: string; limit?: number },
): Array<{ team: string; wins: number; matches: number; winRate: number; goalsFor: number; goalsAgainst: number }> {
  const source = opts.source ?? resolveBestSource(store.matches, opts.competition ?? null, opts.season ?? null);
  if (!source) return [];
  const scoped = store.matches.filter(
    (m) =>
      m.source === source &&
      (!opts.competition || m.competition === opts.competition) &&
      (!opts.season || m.season === opts.season),
  );
  const byTeam = new Map<string, { name: string; wins: number; matches: number; gf: number; ga: number }>();
  for (const m of scoped) {
    const side = opts.venue === 'home' ? m.home : m.away;
    const entry = byTeam.get(side.key) ?? { name: side.name, wins: 0, matches: 0, gf: 0, ga: 0 };
    const gf = opts.venue === 'home' ? m.homeGoals : m.awayGoals;
    const ga = opts.venue === 'home' ? m.awayGoals : m.homeGoals;
    entry.matches += 1;
    entry.gf += gf;
    entry.ga += ga;
    if (gf > ga) entry.wins += 1;
    byTeam.set(side.key, entry);
  }
  const rows = [...byTeam.values()].map((e) => ({
    team: e.name,
    wins: e.wins,
    matches: e.matches,
    winRate: e.matches > 0 ? Math.round((e.wins / e.matches) * 1000) / 10 : 0,
    goalsFor: e.gf,
    goalsAgainst: e.ga,
  }));
  rows.sort((a, b) => b.winRate - a.winRate || b.wins - a.wins || b.goalsFor - a.goalsFor);
  return opts.limit ? rows.slice(0, opts.limit) : rows;
}

/** Form string for a team's last N matches, e.g. "W-D-L-W-W". */
export function recentForm(store: DataStore, team: string, n = 5): { form: string; matches: Match[] } {
  const matches = dedupeMatches(
    store.matches.filter((m) => teamMatchesQuery(m.home, team) || teamMatchesQuery(m.away, team)),
  )
    .filter((m) => m.date !== null)
    .sort((a, b) => ((a.date ?? '') < (b.date ?? '') ? 1 : -1));
  const last = matches.slice(0, n);
  const form = last
    .map((m) => {
      const aIsHome = teamMatchesQuery(m.home, team);
      const gf = aIsHome ? m.homeGoals : m.awayGoals;
      const ga = aIsHome ? m.awayGoals : m.homeGoals;
      return gf > ga ? 'W' : gf === ga ? 'D' : 'L';
    })
    .reverse()
    .join('-');
  return { form, matches: last.reverse() };
}

export { COMPETITION_LABELS, teamRanking };
