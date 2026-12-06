/**
 * Team queries: records, goals, performance by competition, home/away splits.
 *
 * Source-selection rule (keeps numbers coherent and never double-counts):
 *  - When BOTH competition and season are given, stats come from the single
 *    best source for that slice (same dataset the standings use).
 *  - Otherwise the filtered set is de-duplicated across sources (exact
 *    fixture duplicates merged), which is safe because overlapping sources
 *    agree on scores.
 */

import { teamMatchesQuery } from '../normalize.js';
import { dedupeMatches, resolveBestSource } from '../store.js';
import type { DataStore } from '../store.js';
import type { Match, TeamRecord } from '../types.js';
import { COMPETITION_LABELS, type CompetitionId } from '../types.js';

export interface TeamStatsOptions {
  team: string;
  competition?: string;
  season?: string;
  /** 'home' | 'away' | undefined (all venues). */
  venue?: 'home' | 'away';
  /** Force a specific source file. */
  source?: string;
}

export interface TeamStatsResult {
  team: string;
  record: TeamRecord;
  /** Breakdown per competition (same filters otherwise). */
  byCompetition: Array<{ competition: string; record: TeamRecord }>;
  /** Source file(s) the numbers come from. */
  sources: string[];
  seasons: string[];
}

/** Matches involving `team` under the given options, before aggregation. */
export function matchesForTeam(store: DataStore, opts: TeamStatsOptions): Match[] {
  const { team, competition, season, venue, source } = opts;
  let pool = store.matches.filter(
    (m) => teamMatchesQuery(m.home, team) || teamMatchesQuery(m.away, team),
  );
  if (competition) pool = pool.filter((m) => m.competition === competition);
  if (season) pool = pool.filter((m) => m.season === season);
  if (venue) {
    pool = pool.filter((m) => (venue === 'home' ? teamMatchesQuery(m.home, team) : teamMatchesQuery(m.away, team)));
  }

  let useSource = source ?? null;
  if (!useSource && competition && season) {
    useSource = resolveBestSource(store.matches, competition, season);
  }
  if (useSource) pool = pool.filter((m) => m.source === useSource);
  else pool = dedupeMatches(pool);

  return pool;
}

/** Aggregate a W/D/L record from the perspective of `team`. */
export function aggregateRecord(team: string, matches: Match[]): TeamRecord {
  let wins = 0;
  let draws = 0;
  let losses = 0;
  let goalsFor = 0;
  let goalsAgainst = 0;
  for (const m of matches) {
    const aIsHome = teamMatchesQuery(m.home, team);
    const gf = aIsHome ? m.homeGoals : m.awayGoals;
    const ga = aIsHome ? m.awayGoals : m.homeGoals;
    goalsFor += gf;
    goalsAgainst += ga;
    if (gf > ga) wins += 1;
    else if (gf === ga) draws += 1;
    else losses += 1;
  }
  const played = matches.length;
  const points = wins * 3 + draws;
  return {
    team,
    matches: played,
    wins,
    draws,
    losses,
    goalsFor,
    goalsAgainst,
    goalDiff: goalsFor - goalsAgainst,
    points,
    winRate: played > 0 ? Math.round((wins / played) * 1000) / 10 : 0,
  };
}

/** Full team stats: overall record + per-competition breakdown. */
export function teamStats(store: DataStore, opts: TeamStatsOptions): TeamStatsResult {
  const matches = matchesForTeam(store, opts);
  const record = aggregateRecord(opts.team, matches);

  const comps = new Map<CompetitionId, Match[]>();
  for (const m of matches) {
    const list = comps.get(m.competition) ?? [];
    list.push(m);
    comps.set(m.competition, list);
  }
  const byCompetition = [...comps.entries()]
    .map(([comp, list]) => ({
      competition: COMPETITION_LABELS[comp],
      record: aggregateRecord(opts.team, list),
    }))
    .sort((a, b) => b.record.points - a.record.points);

  const sources = [...new Set(matches.map((m) => m.source))].sort();
  const seasons = [...new Set(matches.map((m) => m.season).filter((s): s is string => s !== null))].sort();

  return { team: displayNameFor(store, opts.team), record, byCompetition, sources, seasons };
}

/**
 * Rank teams by a metric within a competition/season slice.
 * metric: 'points' | 'goalsFor' | 'goalDiff' | 'wins'.
 * Uses the single best source for the slice (standings-consistent).
 */
export function teamRanking(
  store: DataStore,
  opts: {
    competition: string;
    season?: string;
    metric?: 'points' | 'goalsFor' | 'goalDiff' | 'wins';
    source?: string;
    limit?: number;
  },
): TeamRecord[] {
  const source = opts.source ?? resolveBestSource(store.matches, opts.competition, opts.season);
  if (!source) return [];
  const scoped = store.matches.filter(
    (m) => m.competition === opts.competition && m.source === source &&
      (!opts.season || m.season === opts.season),
  );
  const byTeam = new Map<string, Match[]>();
  for (const m of scoped) {
    for (const side of [m.home, m.away]) {
      const list = byTeam.get(side.key) ?? [];
      list.push(m);
      byTeam.set(side.key, list);
    }
  }
  const metric = opts.metric ?? 'points';
  const rows: TeamRecord[] = [];
  for (const [key, list] of byTeam) {
    const ref = list[0]!.home.key === key ? list[0]!.home : list[0]!.away;
    const record = aggregateRecord(ref.name, list);
    record.team = ref.name;
    rows.push(record);
  }
  rows.sort((a, b) => {
    const av = metricValue(a, metric);
    const bv = metricValue(b, metric);
    if (bv !== av) return bv - av;
    return b.points - a.points || b.goalDiff - a.goalDiff || b.goalsFor - a.goalsFor;
  });
  return opts.limit ? rows.slice(0, opts.limit) : rows;
}

function metricValue(r: TeamRecord, metric: string): number {
  switch (metric) {
    case 'goalsFor': return r.goalsFor;
    case 'goalDiff': return r.goalDiff;
    case 'wins': return r.wins;
    default: return r.points;
  }
}

function displayNameFor(store: DataStore, query: string): string {
  for (const m of store.matches) {
    if (teamMatchesQuery(m.home, query)) return m.home.name;
    if (teamMatchesQuery(m.away, query)) return m.away.name;
  }
  return query;
}
