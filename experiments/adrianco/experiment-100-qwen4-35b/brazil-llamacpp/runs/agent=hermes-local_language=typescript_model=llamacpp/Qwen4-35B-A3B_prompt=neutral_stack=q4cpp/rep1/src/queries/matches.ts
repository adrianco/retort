/**
 * Match queries: search, head-to-head, most recent meeting.
 *
 * Search runs across every source and de-duplicates exact fixture
 * duplicates so the same match is never listed twice; each result keeps its
 * `source` for transparency. When both `team` and `opponent` are given the
 * result also carries a head-to-head summary.
 */

import { teamMatchesQuery } from '../normalize.js';
import { dedupeMatches } from '../store.js';
import type { Match, MatchFilters } from '../types.js';
import { COMPETITION_LABELS } from '../types.js';
import type { DataStore } from '../store.js';
import type { HeadToHeadResult } from '../types.js';

const DEFAULT_LIMIT = 50;

/** Apply MatchFilters to the store's matches; returns de-duplicated results. */
export function searchMatches(store: DataStore, filters: MatchFilters): Match[] {
  const {
    team,
    opponent,
    competition,
    season,
    dateFrom,
    dateTo,
    source,
    round,
    stage,
    limit = DEFAULT_LIMIT,
  } = filters;

  let matches = store.matches;
  if (competition) matches = matches.filter((m) => m.competition === competition);
  if (season) matches = matches.filter((m) => m.season === season);
  if (source) matches = matches.filter((m) => m.source === source);
  if (round) matches = matches.filter((m) => m.round === round);
  if (stage) matches = matches.filter((m) => m.stage === stage);
  if (dateFrom) matches = matches.filter((m) => m.date !== null && m.date >= dateFrom);
  if (dateTo) matches = matches.filter((m) => m.date !== null && m.date <= dateTo);
  if (team) {
    matches = matches.filter(
      (m) => teamMatchesQuery(m.home, team) || teamMatchesQuery(m.away, team),
    );
  }
  if (opponent) {
    matches = matches.filter(
      (m) => teamMatchesQuery(m.home, opponent) || teamMatchesQuery(m.away, opponent),
    );
  }

  const deduped = dedupeMatches(matches);
  deduped.sort(compareMatchesChronological);
  return limit > 0 ? deduped.slice(0, limit) : deduped;
}

/** Chronological ordering; undated matches sort last, then by id for stability. */
export function compareMatchesChronological(a: Match, b: Match): number {
  const ad = a.date ?? '';
  const bd = b.date ?? '';
  if (ad !== bd) {
    if (!ad) return 1;
    if (!bd) return -1;
    return ad < bd ? -1 : 1;
  }
  return a.id.localeCompare(b.id);
}

/**
 * Head-to-head record between two clubs across all sources (and optionally
 * one competition/season). Exact fixture duplicates are merged.
 */
export function headToHead(
  store: DataStore,
  teamA: string,
  teamB: string,
  opts: { competition?: string; season?: string } = {},
): HeadToHeadResult {
  const refA = teamA;
  const refB = teamB;
  let matches = store.matches.filter((m) => {
    const aHome = teamMatchesQuery(m.home, refA);
    const aAway = teamMatchesQuery(m.away, refA);
    const bHome = teamMatchesQuery(m.home, refB);
    const bAway = teamMatchesQuery(m.away, refB);
    // A vs B in either direction, and not A vs A / B vs B.
    return (aHome && bAway) || (aAway && bHome);
  });
  if (opts.competition) matches = matches.filter((m) => m.competition === opts.competition);
  if (opts.season) matches = matches.filter((m) => m.season === opts.season);

  matches = dedupeMatches(matches).sort(compareMatchesChronological);

  let teamAWins = 0;
  let teamBWins = 0;
  let draws = 0;
  let teamAGoals = 0;
  let teamBGoals = 0;
  for (const m of matches) {
    const aIsHome = teamMatchesQuery(m.home, refA);
    const aGoals = aIsHome ? m.homeGoals : m.awayGoals;
    const bGoals = aIsHome ? m.awayGoals : m.homeGoals;
    teamAGoals += aGoals;
    teamBGoals += bGoals;
    if (aGoals > bGoals) teamAWins += 1;
    else if (bGoals > aGoals) teamBWins += 1;
    else draws += 1;
  }

  return {
    teamA: displayNameOf(store, refA),
    teamB: displayNameOf(store, refB),
    totalMatches: matches.length,
    teamAWins,
    teamBWins,
    draws,
    teamAGoals,
    teamBGoals,
    matches,
  };
}

/** The most recent meeting between two clubs, or null if they never met. */
export function lastMeeting(
  store: DataStore,
  teamA: string,
  teamB: string,
): Match | null {
  const h2h = headToHead(store, teamA, teamB);
  if (h2h.matches.length === 0) return null;
  // Matches are chronological ascending; find the latest dated one.
  let latest: Match | null = null;
  for (const m of h2h.matches) {
    if (m.date === null) continue;
    if (latest === null || (m.date >= (latest.date ?? ''))) latest = m;
  }
  return latest ?? h2h.matches[h2h.matches.length - 1] ?? null;
}

/** All distinct competitions a club appears in, across every source. */
export function competitionsOfTeam(store: DataStore, team: string): string[] {
  const found = new Set<string>();
  for (const m of store.matches) {
    if (teamMatchesQuery(m.home, team) || teamMatchesQuery(m.away, team)) {
      found.add(COMPETITION_LABELS[m.competition]);
    }
  }
  return [...found].sort();
}

function displayNameOf(store: DataStore, query: string): string {
  for (const m of store.matches) {
    if (teamMatchesQuery(m.home, query)) return m.home.name;
    if (teamMatchesQuery(m.away, query)) return m.away.name;
  }
  return query;
}
