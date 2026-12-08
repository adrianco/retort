/**
 * Query layer: pure functions over a DataStore that implement the MCP tools.
 *
 * Everything operates on the canonical (de-duplicated) match set unless the
 * caller explicitly asks for a specific source file. Results are structured
 * objects; the format module renders them for LLM consumption.
 */

import type { DataStore } from './data.ts';
import {
  DERBIES,
  FAMILY_LABELS,
  foldText,
  isDerby,
  normalizeTeam,
  teamsMatch,
} from './normalize.ts';
import type {
  CompetitionFamily,
  MatchRecord,
  PlayerRecord,
  RecordSummary,
  SourceFileId,
  StandingRow,
  TeamRef,
} from './types.ts';

// ------------------------------------------------------------------ helpers

/** Filters applied when selecting a scope of matches. */
export interface MatchScope {
  family?: CompetitionFamily | 'all' | null;
  season?: number | null;
  dateFrom?: string | null;
  dateTo?: string | null;
  /** Restrict to one source file (searches the full match set, not canonical). */
  source?: SourceFileId | null;
}

/** Human-readable description of which rows a scope draws from. */
export function describeScope(store: DataStore, scope: MatchScope): string {
  const parts: string[] = [];
  if (scope.source) parts.push(`source file: ${scope.source}`);
  else parts.push('canonical match set (de-duplicated across files)');
  if (scope.family && scope.family !== 'all') parts.push(FAMILY_LABELS[scope.family]);
  if (scope.season != null) parts.push(`season ${scope.season}`);
  if (scope.dateFrom) parts.push(`from ${scope.dateFrom}`);
  if (scope.dateTo) parts.push(`to ${scope.dateTo}`);
  return parts.join(', ');
}

/** Select matches according to a scope. */
export function scopedMatches(store: DataStore, scope: MatchScope): MatchRecord[] {
  const base = scope.source ? store.matches : store.canonical;
  return base.filter((m) => {
    if (scope.source && m.source !== scope.source) return false;
    if (!scope.source) {
      if (scope.family && scope.family !== 'all' && m.family !== scope.family) return false;
    }
    if (scope.season != null && m.season !== scope.season) return false;
    if (scope.dateFrom && (m.date === null || m.date < scope.dateFrom)) return false;
    if (scope.dateTo && (m.date === null || m.date > scope.dateTo)) return false;
    return true;
  });
}

/** Win/draw/loss record for one team across a list of matches. */
export function recordForTeam(matches: MatchRecord[], team: TeamRef): RecordSummary {
  let wins = 0;
  let draws = 0;
  let losses = 0;
  let goalsFor = 0;
  let goalsAgainst = 0;
  let played = 0;
  let unavailable = 0;
  for (const m of matches) {
    const isHome = teamsMatch(m.home, team);
    const isAway = teamsMatch(m.away, team);
    if (!isHome && !isAway) continue;
    if (m.homeGoals === null || m.awayGoals === null) {
      unavailable += 1;
      continue;
    }
    played += 1;
    const gf = isHome ? m.homeGoals : m.awayGoals;
    const ga = isHome ? m.awayGoals : m.homeGoals;
    goalsFor += gf;
    goalsAgainst += ga;
    if (gf > ga) wins += 1;
    else if (gf === ga) draws += 1;
    else losses += 1;
  }
  return {
    matches: played,
    wins,
    draws,
    losses,
    goalsFor,
    goalsAgainst,
    winRate: played > 0 ? (wins / played) * 100 : 0,
    unavailableResults: unavailable,
  };
}

// ----------------------------------------------------------- match queries

export interface MatchSearchResult {
  total: number;
  shown: number;
  limit: number;
  truncated: boolean;
  matches: MatchRecord[];
  scopeNote: string;
}

export interface MatchSearchFilters extends MatchScope {
  /** Either side. */
  team?: string | null;
  homeTeam?: string | null;
  awayTeam?: string | null;
  /** Used together with `team`/`homeTeam`/`awayTeam`: the opposing side. */
  opponent?: string | null;
  round?: string | null;
  stage?: string | null;
  derbyOnly?: boolean;
  limit?: number;
}

/** Search matches by team(s), competition, season, date range, round, stage. */
export function searchMatches(store: DataStore, filters: MatchSearchFilters): MatchSearchResult {
  const scope: MatchScope = {
    family: filters.family ?? 'all',
    season: filters.season ?? null,
    dateFrom: filters.dateFrom ?? null,
    dateTo: filters.dateTo ?? null,
    source: filters.source ?? null,
  };
  const teamQ = filters.team ? normalizeTeam(filters.team) : null;
  const homeQ = filters.homeTeam ? normalizeTeam(filters.homeTeam) : null;
  const awayQ = filters.awayTeam ? normalizeTeam(filters.awayTeam) : null;
  const oppQ = filters.opponent ? normalizeTeam(filters.opponent) : null;
  const roundQ = (filters.round ?? '').trim();
  const stageQ = foldText(filters.stage ?? '');

  let matches = scopedMatches(store, scope);

  if (teamQ || homeQ || awayQ) {
    matches = matches.filter((m) => {
      if (teamQ && !(teamsMatch(m.home, teamQ) || teamsMatch(m.away, teamQ))) return false;
      if (homeQ && !teamsMatch(m.home, homeQ)) return false;
      if (awayQ && !teamsMatch(m.away, awayQ)) return false;
      return true;
    });
  }
  if (oppQ) {
    matches = matches.filter((m) => {
      if (homeQ) return teamsMatch(m.away, oppQ);
      if (awayQ) return teamsMatch(m.home, oppQ);
      if (teamQ) {
        const homeHit = teamsMatch(m.home, teamQ);
        const awayHit = teamsMatch(m.away, teamQ);
        if (homeHit && !awayHit) return teamsMatch(m.away, oppQ);
        if (awayHit && !homeHit) return teamsMatch(m.home, oppQ);
        return homeHit && awayHit;
      }
      // Opponent given without a primary team: either side.
      return teamsMatch(m.home, oppQ) || teamsMatch(m.away, oppQ);
    });
  }
  if (roundQ !== '') {
    matches = matches.filter((m) => {
      const r = (m.round ?? '').trim();
      if (r === roundQ) return true;
      const rn = Number(r);
      const qn = Number(roundQ);
      return Number.isFinite(rn) && Number.isFinite(qn) && rn === qn;
    });
  }
  if (stageQ !== '') {
    matches = matches.filter((m) => foldText(m.stage ?? '') === stageQ);
  }
  if (filters.derbyOnly) {
    matches = matches.filter((m) => isDerby(m.home.key, m.away.key).derby);
  }

  const total = matches.length;
  const limit = Math.min(Math.max(filters.limit ?? 50, 1), 500);
  const shown = matches.slice(0, limit);
  return {
    total,
    shown: shown.length,
    limit,
    truncated: total > shown.length,
    matches: shown,
    scopeNote: describeScope(store, scope),
  };
}

// -------------------------------------------------------- head-to-head

export interface HeadToHeadResult {
  teamA: TeamRef;
  teamB: TeamRef;
  matches: MatchRecord[];
  total: number;
  summary: { aWins: number; bWins: number; draws: number; unavailable: number };
  lastMatch: MatchRecord | null;
  firstMatch: MatchRecord | null;
}

/** All matches between two teams plus a win/draw/loss summary. */
export function headToHead(
  store: DataStore,
  teamAQuery: string,
  teamBQuery: string,
  scope: MatchScope = {},
  limit = 100,
): HeadToHeadResult {
  const a = normalizeTeam(teamAQuery);
  const b = normalizeTeam(teamBQuery);
  const matches = scopedMatches(store, { ...scope }).filter((m) => {
    const ab = teamsMatch(m.home, a) && teamsMatch(m.away, b);
    const ba = teamsMatch(m.home, b) && teamsMatch(m.away, a);
    return ab || ba;
  });

  let aWins = 0;
  let bWins = 0;
  let draws = 0;
  let unavailable = 0;
  for (const m of matches) {
    if (m.homeGoals === null || m.awayGoals === null) {
      unavailable += 1;
      continue;
    }
    const aHome = teamsMatch(m.home, a);
    const aGoals = aHome ? m.homeGoals : m.awayGoals;
    const bGoals = aHome ? m.awayGoals : m.homeGoals;
    if (aGoals > bGoals) aWins += 1;
    else if (aGoals < bGoals) bWins += 1;
    else draws += 1;
  }

  return {
    teamA: a,
    teamB: b,
    matches: matches.slice(0, limit),
    total: matches.length,
    summary: { aWins, bWins, draws, unavailable },
    lastMatch: matches.length > 0 ? (matches[matches.length - 1] ?? null) : null,
    firstMatch: matches.length > 0 ? (matches[0] ?? null) : null,
  };
}

// ----------------------------------------------------------- team queries

export interface TeamStatsResult {
  team: TeamRef;
  scopeNote: string;
  venue: 'home' | 'away' | 'all';
  record: RecordSummary;
  home: RecordSummary;
  away: RecordSummary;
  bySeason: Array<{ season: number; record: RecordSummary }>;
  byCompetition: Array<{ family: CompetitionFamily; label: string; record: RecordSummary }>;
  note: string | null;
}

/** Statistics for one team: overall, home/away split, per season/competition. */
export function teamStats(
  store: DataStore,
  teamQuery: string,
  opts: { season?: number | null; family?: CompetitionFamily | 'all' | null; venue?: 'home' | 'away' | 'all' } = {},
): TeamStatsResult {
  const team = normalizeTeam(teamQuery);
  const scope: MatchScope = {
    family: opts.family ?? 'all',
    season: opts.season ?? null,
  };
  let matches = scopedMatches(store, scope).filter(
    (m) => teamsMatch(m.home, team) || teamsMatch(m.away, team),
  );

  const venue = opts.venue ?? 'all';
  let scoped = matches;
  if (venue === 'home') {
    scoped = matches.filter((m) => teamsMatch(m.home, team));
  } else if (venue === 'away') {
    scoped = matches.filter((m) => teamsMatch(m.away, team));
  }

  const record = recordForTeam(scoped, team);
  const home = recordForTeam(
    matches.filter((m) => teamsMatch(m.home, team)),
    team,
  );
  const away = recordForTeam(
    matches.filter((m) => teamsMatch(m.away, team)),
    team,
  );

  const seasons = new Map<number, MatchRecord[]>();
  const families = new Map<CompetitionFamily, MatchRecord[]>();
  for (const m of scoped) {
    if (m.season !== null) {
      const list = seasons.get(m.season);
      if (list) list.push(m);
      else seasons.set(m.season, [m]);
    }
    const list = families.get(m.family);
    if (list) list.push(m);
    else families.set(m.family, [m]);
  }

  const bySeason = [...seasons.entries()]
    .sort((x, y) => x[0] - y[0])
    .map(([season, list]) => ({ season, record: recordForTeam(list, team) }));
  const byCompetition = [...families.entries()]
    .map(([family, list]) => ({
      family,
      label: FAMILY_LABELS[family],
      record: recordForTeam(list, team),
    }))
    .sort((x, y) => y.record.matches - x.record.matches);

  let note: string | null = null;
  if (record.unavailableResults > 0) {
    note = `${record.unavailableResults} match(es) in scope had no result in the source data ("NA") and are excluded from the record.`;
  }

  return {
    team,
    venue,
    scopeNote: describeScope(store, scope) + (venue !== 'all' ? `, ${venue} matches only` : ''),
    record,
    home,
    away,
    bySeason,
    byCompetition,
    note,
  };
}

export interface TeamCompetitionsResult {
  team: TeamRef;
  competitions: Array<{
    family: CompetitionFamily;
    label: string;
    matches: number;
    wins: number;
    draws: number;
    losses: number;
    goalsFor: number;
    goalsAgainst: number;
    seasons: number[];
    sources: SourceFileId[];
  }>;
  totalMatches: number;
}

/** Which competitions a team appeared in, with per-competition records. */
export function teamCompetitions(store: DataStore, teamQuery: string): TeamCompetitionsResult {
  const team = normalizeTeam(teamQuery);
  const matches = store.canonical.filter(
    (m) => teamsMatch(m.home, team) || teamsMatch(m.away, team),
  );
  const byFamily = new Map<CompetitionFamily, MatchRecord[]>();
  for (const m of matches) {
    const list = byFamily.get(m.family);
    if (list) list.push(m);
    else byFamily.set(m.family, [m]);
  }
  const competitions = [...byFamily.entries()]
    .map(([family, list]) => {
      const rec = recordForTeam(list, team);
      const seasonSet = new Set<number>();
      const sources = new Set<SourceFileId>();
      for (const m of list) {
        if (m.season !== null) seasonSet.add(m.season);
        sources.add(m.source);
      }
      return {
        family,
        label: FAMILY_LABELS[family],
        matches: list.length,
        wins: rec.wins,
        draws: rec.draws,
        losses: rec.losses,
        goalsFor: rec.goalsFor,
        goalsAgainst: rec.goalsAgainst,
        seasons: [...seasonSet].sort((x, y) => x - y),
        sources: [...sources],
      };
    })
    .sort((x, y) => y.matches - x.matches);

  return { team, competitions, totalMatches: matches.length };
}

// ------------------------------------------------------------- standings

export interface StandingsResult {
  family: CompetitionFamily;
  label: string;
  season: number;
  sourceNote: string;
  rows: StandingRow[];
  champion: StandingRow | null;
  notes: string[];
}

/**
 * Compute a league table from match results.
 * Tie-breakers follow Brazilian Série A rules: points, then wins, then goal
 * difference, then goals for.
 */
export function computeStandings(store: DataStore, family: CompetitionFamily, season: number): StandingsResult {
  const matches = store.canonical.filter(
    (m) => m.family === family && m.season === season && m.homeGoals !== null && m.awayGoals !== null,
  );
  interface Tally {
    key: string;
    played: number; wins: number; draws: number; losses: number; gf: number; ga: number;
  }
  const tally = new Map<string, Tally>();
  const get = (key: string): Tally => {
    let t = tally.get(key);
    if (!t) {
      t = { key, played: 0, wins: 0, draws: 0, losses: 0, gf: 0, ga: 0 };
      tally.set(key, t);
    }
    return t;
  };

  let excluded = 0;
  const allForSeason = store.canonical.filter((m) => m.family === family && m.season === season);
  excluded = allForSeason.length - matches.length;

  for (const m of allForSeason) {
    if (m.homeGoals === null || m.awayGoals === null) continue;
    const h = get(m.home.key);
    const a = get(m.away.key);
    h.played += 1; a.played += 1;
    h.gf += m.homeGoals; h.ga += m.awayGoals;
    a.gf += m.awayGoals; a.ga += m.homeGoals;
    if (m.homeGoals > m.awayGoals) { h.wins += 1; a.losses += 1; }
    else if (m.homeGoals < m.awayGoals) { a.wins += 1; h.losses += 1; }
    else { h.draws += 1; a.draws += 1; }
  }

  const rows: StandingRow[] = [...tally.values()]
    .map((t) => ({
      rank: 0,
      teamKey: t.key,
      team: store.displayForTeamKey(t.key),
      played: t.played,
      wins: t.wins,
      draws: t.draws,
      losses: t.losses,
      goalsFor: t.gf,
      goalsAgainst: t.ga,
      goalDifference: t.gf - t.ga,
      points: t.wins * 3 + t.draws,
    }))
    .sort(
      (x, y) =>
        y.points - x.points ||
        y.wins - x.wins ||
        y.goalDifference - x.goalDifference ||
        y.goalsFor - x.goalsFor ||
        x.team.localeCompare(y.team),
    );
  rows.forEach((r, i) => { r.rank = i + 1; });

  const notes: string[] = [];
  const primary = primarySourceFor(family, season);
  notes.push(`Calculated from ${matches.length} matches (primary source: ${primary}).`);
  if (excluded > 0) {
    notes.push(`${excluded} match(es) with unavailable results excluded.`);
  }
  if (family === 'brasileirao' && season <= 2005) {
    notes.push('2003-2005 editions included more than 20 clubs; this table mixes divisions.');
  }

  return {
    family,
    label: FAMILY_LABELS[family],
    season,
    sourceNote: `primary source: ${primary}`,
    rows,
    champion: rows.length > 0 ? (rows[0] ?? null) : null,
    notes,
  };
}

function primarySourceFor(family: CompetitionFamily, season: number): SourceFileId {
  if (family === 'brasileirao') {
    if (season >= 2012 && season <= 2022) return 'brasileirao';
    if (season >= 2003 && season <= 2011) return 'historic';
    return 'brfootball';
  }
  if (family === 'copa-do-brasil') {
    return season >= 2012 && season <= 2021 ? 'cup' : 'brfootball';
  }
  if (family === 'libertadores') return 'libertadores';
  return 'brfootball';
}

export interface RelegationResult {
  family: CompetitionFamily;
  label: string;
  season: number;
  nextSeason: number;
  bottom: StandingRow[];
  relegated: StandingRow[];
  note: string;
}

/**
 * Infer relegation from the data: the bottom 4 of a season's table that do
 * not appear in the following season's table. (The datasets do not carry
 * official relegation decisions, so this is an inference.)
 */
export function inferRelegation(store: DataStore, family: CompetitionFamily, season: number): RelegationResult {
  const table = computeStandings(store, family, season);
  const next = computeStandings(store, family, season + 1);
  const bottom = table.rows.slice(-4);
  // If the next season is not in the data at all, we cannot infer anything —
  // every bottom-4 club would otherwise look "missing".
  const noNextSeason = next.rows.length === 0;
  const nextKeys = new Set(next.rows.map((r) => r.teamKey));
  const relegated = noNextSeason ? [] : bottom.filter((r) => !nextKeys.has(r.teamKey));
  return {
    family,
    label: table.label,
    season,
    nextSeason: season + 1,
    bottom,
    relegated,
    note: noNextSeason
      ? `No data for ${season + 1}, so relegation after ${season} cannot be inferred from the datasets.`
      : 'Inferred from match data: bottom-4 teams of this season missing from the next season. ' +
        'Official relegation decisions are not part of the datasets.',
  };
}

// ---------------------------------------------------------- dataset stats

export interface BigWin {
  date: string | null;
  home: string;
  away: string;
  homeGoals: number;
  awayGoals: number;
  competition: string;
  season: number | null;
  margin: number;
}

export interface DatasetStatsResult {
  scopeNote: string;
  matchesWithResult: number;
  totalGoals: number;
  avgGoals: number;
  homeWins: number;
  draws: number;
  awayWins: number;
  homeWinRate: number;
  drawRate: number;
  awayWinRate: number;
  homeGoals: number;
  awayGoals: number;
  biggestWins: BigWin[];
  highestScoring: BigWin | null;
  comparisons: Array<{
    season: number;
    matches: number;
    avgGoals: number;
    homeWinRate: number;
    champion: string | null;
  }> | null;
}

/** Aggregate statistics over a scope, plus biggest wins and season comparisons. */
export function datasetStats(
  store: DataStore,
  opts: {
    family?: CompetitionFamily | 'all' | null;
    season?: number | null;
    compareSeasons?: number[] | null;
    topN?: number;
  } = {},
): DatasetStatsResult {
  const scope: MatchScope = {
    family: opts.family ?? 'all',
    season: opts.season ?? null,
  };
  const matches = scopedMatches(store, scope).filter(
    (m) => m.homeGoals !== null && m.awayGoals !== null,
  );

  let homeWins = 0;
  let draws = 0;
  let awayWins = 0;
  let totalGoals = 0;
  let homeGoals = 0;
  let awayGoals = 0;
  const wins: BigWin[] = [];
  for (const m of matches) {
    const hg = m.homeGoals as number;
    const ag = m.awayGoals as number;
    totalGoals += hg + ag;
    homeGoals += hg;
    awayGoals += ag;
    if (hg > ag) homeWins += 1;
    else if (hg < ag) awayWins += 1;
    else draws += 1;
    wins.push({
      date: m.date,
      home: m.home.display,
      away: m.away.display,
      homeGoals: hg,
      awayGoals: ag,
      competition: m.competition,
      season: m.season,
      margin: Math.abs(hg - ag),
    });
  }
  wins.sort((x, y) => y.margin - x.margin || y.homeGoals + y.awayGoals - (x.homeGoals + x.awayGoals));
  const topN = Math.min(Math.max(opts.topN ?? 10, 1), 50);
  const highestScoring =
    wins.length > 0
      ? [...wins].sort((x, y) => y.homeGoals + y.awayGoals - (x.homeGoals + x.awayGoals))[0] ?? null
      : null;

  let comparisons: DatasetStatsResult['comparisons'] = null;
  if (opts.compareSeasons && opts.compareSeasons.length > 0) {
    comparisons = opts.compareSeasons.map((season) => {
      const seasonMatches = scopedMatches(store, {
        family: opts.family ?? 'all',
        season,
      }).filter((m) => m.homeGoals !== null && m.awayGoals !== null);
      let hw = 0;
      let goals = 0;
      for (const m of seasonMatches) {
        goals += (m.homeGoals as number) + (m.awayGoals as number);
        if ((m.homeGoals as number) > (m.awayGoals as number)) hw += 1;
      }
      const champ =
        opts.family && opts.family !== 'all'
          ? computeStandings(store, opts.family, season).champion
          : null;
      return {
        season,
        matches: seasonMatches.length,
        avgGoals: seasonMatches.length > 0 ? goals / seasonMatches.length : 0,
        homeWinRate: seasonMatches.length > 0 ? (hw / seasonMatches.length) * 100 : 0,
        champion: champ ? `${champ.team} (${champ.points} pts)` : null,
      };
    });
  }

  const n = matches.length;
  return {
    scopeNote: describeScope(store, scope),
    matchesWithResult: n,
    totalGoals,
    avgGoals: n > 0 ? totalGoals / n : 0,
    homeWins,
    draws,
    awayWins,
    homeWinRate: n > 0 ? (homeWins / n) * 100 : 0,
    drawRate: n > 0 ? (draws / n) * 100 : 0,
    awayWinRate: n > 0 ? (awayWins / n) * 100 : 0,
    homeGoals,
    awayGoals,
    biggestWins: wins.slice(0, topN),
    highestScoring,
    comparisons,
  };
}

// -------------------------------------------------------------- rankings

export type RankingMetric =
  | 'points' | 'wins' | 'draws' | 'losses'
  | 'goals_for' | 'goals_against' | 'goal_difference'
  | 'win_rate' | 'home_win_rate' | 'away_win_rate'
  | 'home_wins' | 'away_wins';

export interface RankingResult {
  metric: RankingMetric;
  metricLabel: string;
  scopeNote: string;
  minMatches: number;
  rows: Array<{
    rank: number;
    teamKey: string;
    team: string;
    value: number;
    played: number;
    wins: number;
    draws: number;
    losses: number;
    goalsFor: number;
    goalsAgainst: number;
    homePlayed: number;
    homeWins: number;
    awayPlayed: number;
    awayWins: number;
  }>;
}

const METRIC_LABELS: Record<RankingMetric, string> = {
  points: 'points',
  wins: 'wins',
  draws: 'draws',
  losses: 'losses',
  goals_for: 'goals scored',
  goals_against: 'goals conceded',
  goal_difference: 'goal difference',
  win_rate: 'win rate %',
  home_win_rate: 'home win rate %',
  away_win_rate: 'away win rate %',
  home_wins: 'home wins',
  away_wins: 'away wins',
};

/** Rank teams by a metric within a scope (e.g. best away record in 2023). */
export function teamRankings(
  store: DataStore,
  opts: {
    metric: RankingMetric;
    family?: CompetitionFamily | 'all' | null;
    season?: number | null;
    minMatches?: number;
    limit?: number;
    /** Restrict to Brazilian clubs and Brazilian competitions (drops Libertadores-only clubs). */
    brazilianOnly?: boolean;
  },
): RankingResult {
  const scope: MatchScope = { family: opts.family ?? 'all', season: opts.season ?? null };
  let matches = scopedMatches(store, scope).filter(
    (m) => m.homeGoals !== null && m.awayGoals !== null,
  );
  if (opts.brazilianOnly) {
    // Drop matches from the international Libertadores competition ...
    matches = matches.filter((m) => m.family !== 'libertadores');
  }

  interface Agg {
    key: string;
    played: number; wins: number; draws: number; losses: number;
    gf: number; ga: number;
    homePlayed: number; homeWins: number;
    awayPlayed: number; awayWins: number;
  }
  const aggs = new Map<string, Agg>();
  const get = (key: string): Agg => {
    let a = aggs.get(key);
    if (!a) {
      a = {
        key, played: 0, wins: 0, draws: 0, losses: 0, gf: 0, ga: 0,
        homePlayed: 0, homeWins: 0, awayPlayed: 0, awayWins: 0,
      };
      aggs.set(key, a);
    }
    return a;
  };
  for (const m of matches) {
    const hg = m.homeGoals as number;
    const ag = m.awayGoals as number;
    const h = get(m.home.key);
    const a = get(m.away.key);
    h.played += 1; a.played += 1;
    h.homePlayed += 1; a.awayPlayed += 1;
    h.gf += hg; h.ga += ag;
    a.gf += ag; a.ga += hg;
    if (hg > ag) {
      h.wins += 1; h.homeWins += 1; a.losses += 1;
    } else if (hg < ag) {
      a.wins += 1; a.awayWins += 1; h.losses += 1;
    } else {
      h.draws += 1; a.draws += 1;
    }
  }

  const metric = opts.metric;
  const valueOf = (a: Agg): number => {
    switch (metric) {
      case 'points': return a.wins * 3 + a.draws;
      case 'wins': return a.wins;
      case 'draws': return a.draws;
      case 'losses': return a.losses;
      case 'goals_for': return a.gf;
      case 'goals_against': return a.ga;
      case 'goal_difference': return a.gf - a.ga;
      case 'win_rate': return a.played > 0 ? (a.wins / a.played) * 100 : 0;
      case 'home_win_rate': return a.homePlayed > 0 ? (a.homeWins / a.homePlayed) * 100 : 0;
      case 'away_win_rate': return a.awayPlayed > 0 ? (a.awayWins / a.awayPlayed) * 100 : 0;
      case 'home_wins': return a.homeWins;
      case 'away_wins': return a.awayWins;
    }
  };
  const minMatches = opts.minMatches ?? 0;
  const limit = Math.min(Math.max(opts.limit ?? 10, 1), 100);

  let candidates = [...aggs.values()];
  if (opts.brazilianOnly) {
    candidates = candidates.filter((a) => store.isBrazilianClub(a.key));
  }
  const rows = candidates
    .filter((a) => a.played >= minMatches)
    .map((a) => ({
      rank: 0,
      teamKey: a.key,
      team: store.displayForTeamKey(a.key),
      value: valueOf(a),
      played: a.played,
      wins: a.wins,
      draws: a.draws,
      losses: a.losses,
      goalsFor: a.gf,
      goalsAgainst: a.ga,
      homePlayed: a.homePlayed,
      homeWins: a.homeWins,
      awayPlayed: a.awayPlayed,
      awayWins: a.awayWins,
    }))
    .sort((x, y) => y.value - x.value || y.played - x.played || x.team.localeCompare(y.team))
    .slice(0, limit);
  rows.forEach((r, i) => { r.rank = i + 1; });

  return {
    metric,
    metricLabel: METRIC_LABELS[metric],
    scopeNote:
      describeScope(store, scope) +
      (opts.brazilianOnly ? ', Brazilian clubs/competitions only' : '') +
      (minMatches > 0 ? `, min ${minMatches} matches played` : ''),
    minMatches,
    rows,
  };
}

// --------------------------------------------------------- player queries

export interface PlayerSearchFilters {
  name?: string | null;
  nationality?: string | null;
  club?: string | null;
  position?: string | null;
  positionFamily?: 'GK' | 'DF' | 'MF' | 'FW' | null;
  minOverall?: number | null;
  minPotential?: number | null;
  /** Only players whose club also appears in the match data. */
  clubInMatchData?: boolean;
  /** Only players at clubs that played in Brazilian competitions (not Libertadores-only). */
  brazilianClubOnly?: boolean;
}

/** Apply player filters (no sorting, no limit). */
function filterPlayers(store: DataStore, filters: PlayerSearchFilters): PlayerRecord[] {
  const nameQ = foldText(filters.name ?? '');
  const natQ = foldText(filters.nationality ?? '');
  const clubQ = filters.club ? normalizeTeam(filters.club) : null;
  const posQ = (filters.position ?? '').trim().toUpperCase();

  let players = store.players;
  if (nameQ !== '') {
    players = players.filter((p) => p.nameKey.includes(nameQ));
  }
  if (natQ !== '') {
    players = players.filter((p) => foldText(p.nationality).includes(natQ));
  }
  if (clubQ && clubQ.key !== '') {
    players = players.filter((p) => p.clubKey === clubQ.key);
  }
  if (posQ !== '') {
    players = players.filter((p) => p.position.toUpperCase() === posQ);
  }
  if (filters.positionFamily) {
    players = players.filter((p) => p.positionFamily === filters.positionFamily);
  }
  if (filters.minOverall != null) {
    players = players.filter((p) => p.overall >= (filters.minOverall as number));
  }
  if (filters.minPotential != null) {
    players = players.filter((p) => p.potential >= (filters.minPotential as number));
  }
  if (filters.clubInMatchData) {
    players = players.filter((p) => store.isKnownMatchTeam(p.clubKey));
  }
  if (filters.brazilianClubOnly) {
    players = players.filter((p) => store.isBrazilianClub(p.clubKey));
  }
  return players;
}

export interface PlayerSearchResult {
  total: number;
  shown: number;
  limit: number;
  truncated: boolean;
  players: PlayerRecord[];
  filtersNote: string;
}

/** Search/filter the FIFA player database. */
export function searchPlayers(
  store: DataStore,
  filters: PlayerSearchFilters & {
    sortBy?: 'overall' | 'potential' | 'name' | 'age' | 'club' | null;
    limit?: number;
  },
): PlayerSearchResult {
  const filtered = filterPlayers(store, filters);

  const sortBy = filters.sortBy ?? 'overall';
  const sorted = [...filtered];
  switch (sortBy) {
    case 'overall': sorted.sort((a, b) => b.overall - a.overall || a.name.localeCompare(b.name)); break;
    case 'potential': sorted.sort((a, b) => b.potential - a.potential || a.name.localeCompare(b.name)); break;
    case 'name': sorted.sort((a, b) => a.name.localeCompare(b.name)); break;
    case 'age': sorted.sort((a, b) => (a.age ?? 99) - (b.age ?? 99)); break;
    case 'club': sorted.sort((a, b) => a.club.localeCompare(b.club) || b.overall - a.overall); break;
  }

  const total = sorted.length;
  const limit = Math.min(Math.max(filters.limit ?? 25, 1), 500);
  const shown = sorted.slice(0, limit);

  const notes: string[] = [];
  if (filters.nationality) notes.push(`nationality~"${filters.nationality}"`);
  if (clubQNote(filters.club)) notes.push(`club="${filters.club}"`);
  if (filters.name) notes.push(`name~"${filters.name}"`);
  if (filters.position) notes.push(`position="${filters.position}"`);
  if (filters.positionFamily) notes.push(`position family=${filters.positionFamily}`);
  if (filters.brazilianClubOnly) notes.push('Brazilian-competition clubs only');
  if (filters.clubInMatchData) notes.push('clubs present in match data only');

  return {
    total,
    shown: shown.length,
    limit,
    truncated: total > shown.length,
    players: shown,
    filtersNote: notes.length > 0 ? notes.join(', ') : 'no filters',
  };
}

function clubQNote(club: string | null | undefined): boolean {
  if (!club) return false;
  return normalizeTeam(club).key !== '';
}

export interface PlayerStatsResult {
  scopeNote: string;
  count: number;
  avgOverall: number;
  avgPotential: number;
  avgAge: number | null;
  byClub: Array<{
    club: string;
    clubKey: string;
    count: number;
    avgOverall: number;
    topPlayer: PlayerRecord | null;
  }>;
  byNationality: Array<{ nationality: string; count: number }>;
  top: PlayerRecord[];
  note: string | null;
}

/** Aggregate player statistics over the full filtered set, grouped by club/nationality. */
export function playerStats(store: DataStore, filters: PlayerSearchFilters): PlayerStatsResult {
  const list = filterPlayers(store, filters);

  const byClub = new Map<string, PlayerRecord[]>();
  const byNat = new Map<string, number>();
  for (const p of list) {
    const ck = p.clubKey || '(no club)';
    const arr = byClub.get(ck);
    if (arr) arr.push(p);
    else byClub.set(ck, [p]);
    byNat.set(p.nationality, (byNat.get(p.nationality) ?? 0) + 1);
  }

  const clubRows = [...byClub.entries()]
    .map(([clubKey, arr]) => {
      const club = arr[0]?.club ?? clubKey;
      const avg = arr.reduce((s, p) => s + p.overall, 0) / arr.length;
      const top = [...arr].sort((a, b) => b.overall - a.overall)[0] ?? null;
      return { club, clubKey, count: arr.length, avgOverall: avg, topPlayer: top };
    })
    .sort((a, b) => b.count - a.count || b.avgOverall - a.avgOverall);

  const natRows = [...byNat.entries()]
    .map(([nationality, count]) => ({ nationality, count }))
    .sort((a, b) => b.count - a.count);

  const avgAgeValues = list.map((p) => p.age).filter((a): a is number => a !== null);
  const notes: string[] = [];
  if (filters.nationality) notes.push(`nationality~"${filters.nationality}"`);
  if (filters.club) notes.push(`club="${filters.club}"`);
  if (filters.brazilianClubOnly) notes.push('Brazilian-competition clubs only');

  return {
    scopeNote: notes.length > 0 ? notes.join(', ') : 'all players',
    count: list.length,
    avgOverall: list.length > 0 ? list.reduce((s, p) => s + p.overall, 0) / list.length : 0,
    avgPotential: list.length > 0 ? list.reduce((s, p) => s + p.potential, 0) / list.length : 0,
    avgAge: avgAgeValues.length > 0
      ? avgAgeValues.reduce((s, a) => s + a, 0) / avgAgeValues.length
      : null,
    byClub: clubRows,
    byNationality: natRows,
    top: [...list].sort((a, b) => b.overall - a.overall).slice(0, 10),
    note: filters.brazilianClubOnly
      ? 'Clubs are identified by normalised name; a foreign club sharing a name with a Brazilian ' +
        'club (e.g. River Plate in Argentina vs a Brazilian state-league club) can be conflated.'
      : null,
  };
}

/** Look up players by (fuzzy) name; returns all candidates. */
export function findPlayersByName(store: DataStore, name: string): PlayerRecord[] {
  const q = foldText(name);
  if (q === '') return [];
  const exact = store.players.filter((p) => p.nameKey === q);
  if (exact.length > 0) return exact;
  return store.players.filter((p) => p.nameKey.includes(q));
}

/**
 * Friendly explanation for a club filter that matched no players: distinguishes
 * "club known from match data but absent from the FIFA extract" from
 * "club not recognised at all", and lists the Brazilian clubs that ARE present.
 */
export function emptyClubMessage(store: DataStore, clubQuery: string): string {
  const clubQ = normalizeTeam(clubQuery);
  const inFifa = new Map<string, string>();
  for (const p of store.players) {
    if (p.clubKey && store.isBrazilianClub(p.clubKey) && !inFifa.has(p.clubKey)) {
      inFifa.set(p.clubKey, p.club);
    }
  }
  const clubs = [...inFifa.values()].sort();
  if (store.isKnownMatchTeam(clubQ.key)) {
    return (
      `No players with club "${clubQuery}" in the FIFA player dataset. ` +
      `The club does appear in the match data (normalised key: ${clubQ.key}), but this FIFA ` +
      `extract only includes these Brazilian clubs: ${clubs.join(', ')}.`
    );
  }
  return (
    `No players found for club "${clubQuery}". Brazilian clubs available in the FIFA ` +
    `dataset: ${clubs.join(', ')}.`
  );
}

/** Derby pairs known to the server (for the derbies tool). */
export function derbyList(store: DataStore): Array<{ a: string; b: string; name: string; matches: number }> {
  return DERBIES.map((d) => {
    const a = normalizeTeam(d.a);
    const b = normalizeTeam(d.b);
    const matches = store.canonical.filter((m) => {
      const ab = teamsMatch(m.home, a) && teamsMatch(m.away, b);
      const ba = teamsMatch(m.home, b) && teamsMatch(m.away, a);
      return ab || ba;
    }).length;
    return { ...d, matches };
  }).sort((x, y) => y.matches - x.matches);
}