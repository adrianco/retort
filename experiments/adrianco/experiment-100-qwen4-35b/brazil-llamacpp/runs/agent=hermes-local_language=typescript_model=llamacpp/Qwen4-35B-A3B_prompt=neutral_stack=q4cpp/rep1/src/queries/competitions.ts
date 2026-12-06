/**
 * Competition queries: league standings computed from match results.
 *
 * Standings are always computed from ONE coherent dataset (the best source
 * for the competition+season), because the Brasileirão is covered by three
 * sources with partially distinct fixture sets — mixing them would produce
 * seasons with more than 38 matches per team.
 */

import { resolveBestSource } from '../store.js';
import type { DataStore } from '../store.js';
import type { Match, StandingsRow, TeamRecord } from '../types.js';
import { aggregateRecord } from './teams.js';

export interface StandingsResult {
  competition: string;
  season: string;
  source: string;
  rows: StandingsRow[];
  /** True when the dataset looks like a complete single round-robin season. */
  complete: boolean;
}

/** Compute a league table for one competition + season. */
export function getStandings(
  store: DataStore,
  competition: string,
  season: string,
  source?: string,
): StandingsResult | null {
  const chosen = source ?? resolveBestSource(store.matches, competition, season);
  if (!chosen) return null;
  const scoped = store.matches.filter(
    (m) => m.competition === competition && m.season === season && m.source === chosen,
  );
  if (scoped.length === 0) return null;

  const byTeam = new Map<string, { name: string; matches: Match[] }>();
  for (const m of scoped) {
    for (const side of [m.home, m.away]) {
      const entry = byTeam.get(side.key) ?? { name: side.name, matches: [] };
      entry.matches.push(m);
      byTeam.set(side.key, entry);
    }
  }

  const rows: TeamRecord[] = [];
  for (const [, entry] of byTeam) {
    const record = aggregateRecord(entry.name, entry.matches);
    record.team = entry.name;
    rows.push(record);
  }
  rows.sort(
    (a, b) =>
      b.points - a.points ||
      b.goalDiff - a.goalDiff ||
      b.goalsFor - a.goalsFor ||
      a.team.localeCompare(b.team, 'pt-BR'),
  );

  const standings: StandingsRow[] = rows.map((r, i) => ({ ...r, rank: i + 1 }));
  const playedValues = new Set(standings.map((r) => r.matches));
  const complete =
    playedValues.size === 1 && [...playedValues][0] !== undefined &&
    Number([...playedValues][0]) > 0;

  return { competition, season, source: chosen, rows: standings, complete };
}

/** Seasons available for a competition (from any source). */
export function seasonsOfCompetition(store: DataStore, competition: string): string[] {
  const seasons = new Set<string>();
  for (const m of store.matches) {
    if (m.competition === competition && m.season) seasons.add(m.season);
  }
  return [...seasons].sort();
}

export interface ParticipantChange {
  competition: string;
  fromSeason: string;
  toSeason: string;
  /** Teams in the from-season table but not the to-season table (relegated). */
  departed: string[];
  /** Teams in the to-season table but not the from-season table (promoted). */
  arrived: string[];
  fromSource: string;
  toSource: string;
}

/**
 * Which teams dropped out of / arrived in a competition between two
 * consecutive seasons. Answers questions like "Which teams were relegated
 * in 2020?" (i.e. after the 2019 season) from match-derived standings.
 * Team identity goes through the canonical registry, so names normalize
 * consistently even when the two seasons come from different source files.
 */
export function participantsChange(
  store: DataStore,
  competition: string,
  fromSeason: string,
  toSeason: string,
): ParticipantChange | null {
  const from = getStandings(store, competition, fromSeason);
  const to = getStandings(store, competition, toSeason);
  if (!from || !to) return null;
  const fromTeams = new Set(from.rows.map((r) => r.team));
  const toTeams = new Set(to.rows.map((r) => r.team));
  const departed: string[] = [];
  for (const team of fromTeams) {
    if (!toTeams.has(team)) departed.push(team);
  }
  const arrived: string[] = [];
  for (const team of toTeams) {
    if (!fromTeams.has(team)) arrived.push(team);
  }
  departed.sort((a, b) => a.localeCompare(b, 'pt-BR'));
  arrived.sort((a, b) => a.localeCompare(b, 'pt-BR'));
  return {
    competition,
    fromSeason,
    toSeason,
    departed,
    arrived,
    fromSource: from.source,
    toSource: to.source,
  };
}

/** All competitions present in the data with their season ranges. */
export function competitionOverview(store: DataStore): Array<{
  competition: string;
  seasons: string[];
  matches: number;
  sources: string[];
}> {
  const byComp = new Map<string, { seasons: Set<string>; matches: number; sources: Set<string> }>();
  for (const m of store.matches) {
    const entry = byComp.get(m.competition) ?? { seasons: new Set(), matches: 0, sources: new Set() };
    entry.matches += 1;
    if (m.season) entry.seasons.add(m.season);
    entry.sources.add(m.source);
    byComp.set(m.competition, entry);
  }
  return [...byComp.entries()]
    .map(([competition, e]) => ({
      competition,
      seasons: [...e.seasons].sort(),
      matches: e.matches,
      sources: [...e.sources].sort(),
    }))
    .sort((a, b) => b.matches - a.matches);
}
