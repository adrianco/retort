/**
 * Query engine over the DataStore knowledge graph.
 *
 * Every function is pure/synchronous over the loaded store — whole-dataset
 * scans over ~17k matches run in single-digit milliseconds, far under the
 * 2s/5s latency budgets in the specification.
 */

import { COMPETITION_NAMES, datasetInfo, type DataStore } from './datastore.js';
import { foldText, normalizeTeamName } from './normalize.js';
import type {
  CompetitionId,
  DatasetInfo,
  HeadToHead,
  MatchFilter,
  MatchRecord,
  PlayerRecord,
  RecordSummary,
  StandingRow,
} from './types.js';

// ---------------------------------------------------------------------------
// Team resolution
// ---------------------------------------------------------------------------

export interface TeamResolution {
  key: string;
  display: string;
  /** Similar canonical keys when the exact name was not found. */
  suggestions: string[];
}

/**
 * Resolve a user-supplied team name (any spelling from any dataset) to a
 * canonical key known to the match data.
 */
export function resolveTeam(store: DataStore, name: string): TeamResolution | null {
  const { key } = normalizeTeamName(name);
  if (!key) return null;
  if (store.matchesByTeam.has(key)) {
    return { key, display: store.teamDisplayNames.get(key) ?? key, suggestions: [] };
  }
  // Fuzzy fallback: substring / prefix matches over canonical keys.
  const folded = foldText(name);
  const suggestions: string[] = [];
  for (const candidate of store.matchesByTeam.keys()) {
    if (candidate.includes(folded) || folded.includes(candidate) || candidate.startsWith(folded.slice(0, 4))) {
      suggestions.push(store.teamDisplayNames.get(candidate) ?? candidate);
    }
    if (suggestions.length >= 8) break;
  }
  return { key, display: name, suggestions };
}

export function teamDisplayName(store: DataStore, key: string): string {
  return store.teamDisplayNames.get(key) ?? key;
}

// ---------------------------------------------------------------------------
// Match search
// ---------------------------------------------------------------------------

export interface MatchSearchResult {
  matches: MatchRecord[];
  totalMatched: number;
  returned: number;
  note?: string;
}

/** Search matches with arbitrary filters. */
export function searchMatches(store: DataStore, filter: MatchFilter): MatchSearchResult {
  const limit = Math.min(Math.max(filter.limit ?? 50, 1), 500);
  let pool: MatchRecord[];
  if (filter.competitionId) {
    pool = store.matchesByCompetition.get(filter.competitionId) ?? [];
  } else if (filter.season !== undefined) {
    pool = store.matchesBySeason.get(filter.season) ?? [];
  } else {
    pool = store.matches;
  }

  const teamKeys: string[] = [];
  for (const raw of [filter.team, filter.homeTeam, filter.awayTeam]) {
    if (raw) {
      const res = resolveTeam(store, raw);
      if (res) teamKeys.push(res.key);
    }
  }

  let out = pool;
  if (filter.homeTeam) {
    const res = resolveTeam(store, filter.homeTeam);
    out = res ? out.filter((m) => m.homeTeamKey === res.key) : [];
  }
  if (filter.awayTeam) {
    const res = resolveTeam(store, filter.awayTeam);
    out = res ? out.filter((m) => m.awayTeamKey === res.key) : [];
  }
  if (filter.team && teamKeys.length > 0 && !filter.homeTeam && !filter.awayTeam) {
    const keys = new Set(teamKeys);
    out = out.filter((m) => keys.has(m.homeTeamKey) || keys.has(m.awayTeamKey));
  }
  if (filter.season !== undefined) {
    out = out.filter((m) => m.season === filter.season);
  }
  if (filter.dateFrom) out = out.filter((m) => m.date !== null && m.date >= filter.dateFrom!);
  if (filter.dateTo) out = out.filter((m) => m.date !== null && m.date <= filter.dateTo!);
  if (filter.phase === 'finals') out = out.filter((m) => m.stage === 'final' || m.round === '8');
  if (filter.phase === 'knockout') out = out.filter((m) => m.stage !== null && m.stage !== 'group stage');

  const order = filter.order ?? 'desc';
  out = [...out].sort((a, b) => {
    // Null dates sort last regardless of order.
    if (!a.date && !b.date) return 0;
    if (!a.date) return 1;
    if (!b.date) return -1;
    return order === 'asc' ? a.date.localeCompare(b.date) : b.date.localeCompare(a.date);
  });

  const totalMatched = out.length;
  return {
    matches: out.slice(0, limit),
    totalMatched,
    returned: Math.min(limit, totalMatched),
    note: totalMatched > limit ? `${totalMatched - limit} more matches not shown (limit ${limit}).` : undefined,
  };
}

// ---------------------------------------------------------------------------
// Head-to-head
// ---------------------------------------------------------------------------

/** All matches between two teams (either venue), newest first. */
export function headToHead(
  store: DataStore,
  teamAName: string,
  teamBName: string,
  opts: { competitionId?: CompetitionId; limit?: number } = {},
): HeadToHead | { error: string; suggestions?: string[] } {
  const a = resolveTeam(store, teamAName);
  const b = resolveTeam(store, teamBName);
  if (!a || !b) {
    return {
      error: `Team not found: ${!a ? teamAName : teamBName}`,
      suggestions: [...(a?.suggestions ?? []), ...(b?.suggestions ?? [])],
    };
  }
  if (!store.matchesByTeam.has(a.key) || !store.matchesByTeam.has(b.key)) {
    const missing = !store.matchesByTeam.has(a.key) ? teamAName : teamBName;
    return {
      error: `No matches found for "${missing}"`,
      suggestions: [...a.suggestions, ...b.suggestions],
    };
  }
  if (a.key === b.key) {
    return { error: 'Please provide two different teams.' };
  }
  let pool = store.matches;
  if (opts.competitionId) pool = store.matchesByCompetition.get(opts.competitionId) ?? [];
  const matches = pool
    .filter((m) =>
      (m.homeTeamKey === a.key && m.awayTeamKey === b.key) ||
      (m.homeTeamKey === b.key && m.awayTeamKey === a.key),
    )
    .sort((x, y) => {
      if (!x.date && !y.date) return 0;
      if (!x.date) return 1;
      if (!y.date) return -1;
      return y.date.localeCompare(x.date);
    });

  let aWins = 0;
  let bWins = 0;
  let draws = 0;
  let goalsA = 0;
  let goalsB = 0;
  for (const m of matches) {
    const aIsHome = m.homeTeamKey === a.key;
    const aGoals = aIsHome ? m.homeGoals : m.awayGoals;
    const bGoals = aIsHome ? m.awayGoals : m.homeGoals;
    if (aGoals === null || bGoals === null) continue;
    goalsA += aGoals;
    goalsB += bGoals;
    if (aGoals > bGoals) aWins += 1;
    else if (bGoals > aGoals) bWins += 1;
    else draws += 1;
  }

  const limit = Math.min(Math.max(opts.limit ?? 50, 1), 500);
  return {
    teamA: teamDisplayName(store, a.key),
    teamB: teamDisplayName(store, b.key),
    totalMatches: matches.length,
    aWins,
    bWins,
    draws,
    goalsA,
    goalsB,
    matches: matches.slice(0, limit),
  };
}

// ---------------------------------------------------------------------------
// Team statistics
// ---------------------------------------------------------------------------

export interface TeamStatsResult {
  team: string;
  teamKey: string;
  scope: string;
  record: RecordSummary;
  home: RecordSummary;
  away: RecordSummary;
  byCompetition: Array<{ competition: string; record: RecordSummary }>;
  form: Array<{ date: string | null; result: 'W' | 'D' | 'L'; opponent: string; score: string }>;
  matchesWithUnknownScore: number;
}

function emptySummary(): RecordSummary {
  return { played: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, goalDiff: 0, points: 0, winRate: 0 };
}

function accumulate(summary: RecordSummary, m: MatchRecord, teamKey: string): boolean {
  const isHome = m.homeTeamKey === teamKey;
  const gf = isHome ? m.homeGoals : m.awayGoals;
  const ga = isHome ? m.awayGoals : m.homeGoals;
  if (gf === null || ga === null) return false;
  summary.played += 1;
  summary.goalsFor += gf;
  summary.goalsAgainst += ga;
  summary.goalDiff = summary.goalsFor - summary.goalsAgainst;
  if (gf > ga) {
    summary.wins += 1;
    summary.points += 3;
  } else if (gf === ga) {
    summary.draws += 1;
    summary.points += 1;
  } else {
    summary.losses += 1;
  }
  summary.winRate = summary.played > 0 ? summary.wins / summary.played : 0;
  return true;
}

/** Win/draw/loss record and goals for a team, with optional filters. */
export function teamStats(
  store: DataStore,
  teamName: string,
  opts: { season?: number; competitionId?: CompetitionId; venue?: 'home' | 'away' | 'all' } = {},
): TeamStatsResult | { error: string; suggestions?: string[] } {
  const res = resolveTeam(store, teamName);
  if (!res) return { error: `Could not resolve team: ${teamName}` };
  if (!store.matchesByTeam.has(res.key)) {
    return { error: `No matches found for "${teamName}"`, suggestions: res.suggestions };
  }
  let pool = store.matchesByTeam.get(res.key) ?? [];
  if (opts.season !== undefined) pool = pool.filter((m) => m.season === opts.season);
  if (opts.competitionId) pool = pool.filter((m) => m.competitionId === opts.competitionId);

  const venue = opts.venue ?? 'all';
  const scoped =
    venue === 'home'
      ? pool.filter((m) => m.homeTeamKey === res.key)
      : venue === 'away'
        ? pool.filter((m) => m.awayTeamKey === res.key)
        : pool;

  const record = emptySummary();
  const home = emptySummary();
  const away = emptySummary();
  let unknown = 0;
  for (const m of scoped) {
    const ok = accumulate(record, m, res.key);
    if (!ok) {
      unknown += 1;
      continue;
    }
    if (m.homeTeamKey === res.key) accumulate(home, m, res.key);
    else accumulate(away, m, res.key);
  }

  const byComp = new Map<CompetitionId, RecordSummary>();
  for (const m of pool) {
    let s = byComp.get(m.competitionId);
    if (!s) {
      s = emptySummary();
      byComp.set(m.competitionId, s);
    }
    accumulate(s, m, res.key);
  }

  // Recent form: last 5 decided matches, newest first, from the team's view.
  const form: TeamStatsResult['form'] = [];
  const dated = [...pool]
    .filter((m) => m.winner !== null)
    .sort((a, b) => (b.date ?? '').localeCompare(a.date ?? ''));
  for (const m of dated) {
    if (form.length >= 5) break;
    const isHome = m.homeTeamKey === res.key;
    const opponentKey = isHome ? m.awayTeamKey : m.homeTeamKey;
    const result: 'W' | 'D' | 'L' =
      m.winner === 'draw' ? 'D' : (m.winner === 'home') === isHome ? 'W' : 'L';
    form.push({
      date: m.date,
      result,
      opponent: teamDisplayName(store, opponentKey),
      score: `${m.homeGoals}-${m.awayGoals}`,
    });
  }

  const scopeParts: string[] = [];
  if (opts.season !== undefined) scopeParts.push(String(opts.season));
  if (opts.competitionId) scopeParts.push(COMPETITION_NAMES[opts.competitionId]);
  if (venue !== 'all') scopeParts.push(`${venue} matches only`);

  return {
    team: teamDisplayName(store, res.key),
    teamKey: res.key,
    scope: scopeParts.length > 0 ? scopeParts.join(', ') : 'all competitions, all seasons',
    record,
    home,
    away,
    byCompetition: [...byComp.entries()].map(([id, s]) => ({
      competition: COMPETITION_NAMES[id],
      record: s,
    })),
    form,
    matchesWithUnknownScore: unknown,
  };
}

/** Competitions (and seasons) a team has played in, across all files. */
export function competitionsForTeam(
  store: DataStore,
  teamName: string,
): { team: string; competitions: Array<{ competition: string; matches: number; seasons: string; dateRange: string }> } | { error: string } {
  const res = resolveTeam(store, teamName);
  if (!res || !store.matchesByTeam.has(res.key)) return { error: `No matches found for "${teamName}"` };
  const pool = store.matchesByTeam.get(res.key) ?? [];
  const byComp = new Map<CompetitionId, MatchRecord[]>();
  for (const m of pool) {
    let l = byComp.get(m.competitionId);
    if (!l) {
      l = [];
      byComp.set(m.competitionId, l);
    }
    l.push(m);
  }
  const competitions = [...byComp.entries()].map(([id, list]) => {
    const seasons = [...new Set(list.map((m) => m.season).filter((s): s is number => s !== null))].sort((a, b) => a - b);
    const dates = list.map((m) => m.date).filter((d): d is string => d !== null).sort();
    return {
      competition: COMPETITION_NAMES[id],
      matches: list.length,
      seasons: seasons.length === 0 ? 'n/a' : seasons.length === 1 ? String(seasons[0]) : `${seasons[0]}-${seasons[seasons.length - 1]}`,
      dateRange: dates.length === 0 ? 'n/a' : `${dates[0]} to ${dates[dates.length - 1]}`,
    };
  });
  competitions.sort((a, b) => b.matches - a.matches);
  return { team: teamDisplayName(store, res.key), competitions };
}

// ---------------------------------------------------------------------------
// Standings
// ---------------------------------------------------------------------------

export interface StandingsResult {
  competition: string;
  season: number;
  table: StandingRow[];
  champion?: string;
  relegationZone?: string[];
  excludedMatches: number;
  note?: string;
}

/**
 * Compute a league table from match results (3 points per win).
 * Matches with unknown scores are excluded and reported.
 */
export function standings(
  store: DataStore,
  season: number,
  competitionId: CompetitionId = 'brasileirao-serie-a',
  opts: { markRelegation?: boolean } = {},
): StandingsResult | { error: string } {
  const pool = (store.matchesByCompetition.get(competitionId) ?? []).filter((m) => m.season === season);
  if (pool.length === 0) {
    return { error: `No ${COMPETITION_NAMES[competitionId]} matches found for season ${season}.` };
  }
  const rows = new Map<string, StandingRow>();
  let excluded = 0;
  for (const m of pool) {
    if (m.homeGoals === null || m.awayGoals === null) {
      excluded += 1;
      continue;
    }
    for (const [key, gf, ga] of [
      [m.homeTeamKey, m.homeGoals, m.awayGoals],
      [m.awayTeamKey, m.awayGoals, m.homeGoals],
    ] as Array<[string, number, number]>) {
      if (!key) continue;
      let row = rows.get(key);
      if (!row) {
        row = {
          teamKey: key,
          team: teamDisplayName(store, key),
          played: 0, wins: 0, draws: 0, losses: 0,
          goalsFor: 0, goalsAgainst: 0, goalDiff: 0, points: 0,
        };
        rows.set(key, row);
      }
      row.played += 1;
      row.goalsFor += gf;
      row.goalsAgainst += ga;
      row.goalDiff = row.goalsFor - row.goalsAgainst;
      if (gf > ga) {
        row.wins += 1;
        row.points += 3;
      } else if (gf === ga) {
        row.draws += 1;
        row.points += 1;
      } else {
        row.losses += 1;
      }
    }
  }
  const table = [...rows.values()].sort(
    (a, b) => b.points - a.points || b.goalDiff - a.goalDiff || b.goalsFor - a.goalsFor || a.team.localeCompare(b.team),
  );
  const result: StandingsResult = {
    competition: COMPETITION_NAMES[competitionId],
    season,
    table,
    excludedMatches: excluded,
  };
  if (table.length > 0) result.champion = table[0]!.team;
  if (opts.markRelegation && table.length >= 4) {
    result.relegationZone = table.slice(-4).map((r) => r.team);
  }
  return result;
}

// ---------------------------------------------------------------------------
// Rankings & aggregates
// ---------------------------------------------------------------------------

export type RankingMetric = 'points' | 'goalsFor' | 'goalsAgainst' | 'wins' | 'goalDiff';

/** Rank teams in a competition/season by a metric. */
export function teamRankings(
  store: DataStore,
  competitionId: CompetitionId,
  season: number,
  metric: RankingMetric = 'goalsFor',
  limit = 10,
): { metric: string; season: number; competition: string; rows: Array<{ rank: number; team: string; value: number; played: number }> } | { error: string } {
  const s = standings(store, season, competitionId);
  if ('error' in s) return s;
  const valueOf = (r: StandingRow): number => {
    switch (metric) {
      case 'points': return r.points;
      case 'goalsFor': return r.goalsFor;
      case 'goalsAgainst': return r.goalsAgainst;
      case 'wins': return r.wins;
      case 'goalDiff': return r.goalDiff;
    }
  };
  const rows = [...s.table]
    .sort((a, b) => valueOf(b) - valueOf(a) || a.team.localeCompare(b.team))
    .slice(0, limit)
    .map((r, i) => ({ rank: i + 1, team: r.team, value: valueOf(r), played: r.played }));
  return { metric, season, competition: s.competition, rows };
}

export interface LeagueStats {
  competition: string;
  scope: string;
  matches: number;
  matchesWithScore: number;
  totalGoals: number;
  avgGoalsPerMatch: number;
  homeWins: number;
  draws: number;
  awayWins: number;
  homeWinRate: number;
  drawRate: number;
  awayWinRate: number;
  highestScoringMatch: { date: string | null; line: string; goals: number } | null;
}

/** Aggregate league statistics (goals per match, home/away win rates, ...). */
export function leagueStats(
  store: DataStore,
  opts: { competitionId?: CompetitionId; season?: number; dateFrom?: string; dateTo?: string } = {},
): LeagueStats {
  let pool = store.matches;
  if (opts.competitionId) pool = store.matchesByCompetition.get(opts.competitionId) ?? [];
  if (opts.season !== undefined) pool = pool.filter((m) => m.season === opts.season);
  if (opts.dateFrom) pool = pool.filter((m) => m.date !== null && m.date >= opts.dateFrom!);
  if (opts.dateTo) pool = pool.filter((m) => m.date !== null && m.date <= opts.dateTo!);

  let totalGoals = 0;
  let withScore = 0;
  let homeWins = 0;
  let draws = 0;
  let awayWins = 0;
  let best: { date: string | null; line: string; goals: number } | null = null;
  for (const m of pool) {
    if (m.homeGoals === null || m.awayGoals === null) continue;
    withScore += 1;
    const total = m.homeGoals + m.awayGoals;
    totalGoals += total;
    if (!best || total > best.goals) {
      best = {
        date: m.date,
        line: `${teamDisplayName(store, m.homeTeamKey)} ${m.homeGoals}-${m.awayGoals} ${teamDisplayName(store, m.awayTeamKey)}`,
        goals: total,
      };
    }
    if (m.homeGoals > m.awayGoals) homeWins += 1;
    else if (m.homeGoals === m.awayGoals) draws += 1;
    else awayWins += 1;
  }
  const scopeParts: string[] = [];
  if (opts.season !== undefined) scopeParts.push(String(opts.season));
  if (opts.dateFrom) scopeParts.push(`from ${opts.dateFrom}`);
  if (opts.dateTo) scopeParts.push(`to ${opts.dateTo}`);
  return {
    competition: opts.competitionId ? COMPETITION_NAMES[opts.competitionId] : 'All competitions',
    scope: scopeParts.length > 0 ? scopeParts.join(', ') : 'all seasons',
    matches: pool.length,
    matchesWithScore: withScore,
    totalGoals,
    avgGoalsPerMatch: withScore > 0 ? totalGoals / withScore : 0,
    homeWins,
    draws,
    awayWins,
    homeWinRate: withScore > 0 ? homeWins / withScore : 0,
    drawRate: withScore > 0 ? draws / withScore : 0,
    awayWinRate: withScore > 0 ? awayWins / withScore : 0,
    highestScoringMatch: best,
  };
}

export interface BiggestWin {
  date: string | null;
  competition: string;
  season: number | null;
  line: string;
  margin: number;
}

/** Matches with the largest goal margins. */
export function biggestWins(
  store: DataStore,
  opts: { competitionId?: CompetitionId; season?: number; limit?: number } = {},
): BiggestWin[] {
  let pool = store.matches;
  if (opts.competitionId) pool = store.matchesByCompetition.get(opts.competitionId) ?? [];
  if (opts.season !== undefined) pool = pool.filter((m) => m.season === opts.season);
  const limit = Math.min(Math.max(opts.limit ?? 10, 1), 100);
  return pool
    .filter((m) => m.homeGoals !== null && m.awayGoals !== null)
    .map((m) => ({
      date: m.date,
      competition: m.competition,
      season: m.season,
      line: `${teamDisplayName(store, m.homeTeamKey)} ${m.homeGoals}-${m.awayGoals} ${teamDisplayName(store, m.awayTeamKey)}`,
      margin: Math.abs(m.homeGoals! - m.awayGoals!),
      total: m.homeGoals! + m.awayGoals!,
    }))
    .sort((a, b) => b.margin - a.margin || b.total - a.total || (a.date ?? '').localeCompare(b.date ?? ''))
    .slice(0, limit)
    .map(({ date, competition, season, line, margin }) => ({ date, competition, season, line, margin }));
}

// ---------------------------------------------------------------------------
// Player queries
// ---------------------------------------------------------------------------

export interface PlayerSearchFilters {
  name?: string;
  nationality?: string;
  club?: string;
  position?: string;
  minOverall?: number;
  minPotential?: number;
  minAge?: number;
  maxAge?: number;
  sortBy?: 'overall' | 'potential' | 'name' | 'age' | 'club';
  order?: 'asc' | 'desc';
  limit?: number;
}

export interface PlayerSearchResult {
  players: PlayerRecord[];
  totalMatched: number;
  returned: number;
  note?: string;
}

/** Search/filter the FIFA player database. */
export function searchPlayers(store: DataStore, filters: PlayerSearchFilters): PlayerSearchResult {
  const limit = Math.min(Math.max(filters.limit ?? 25, 1), 500);
  let pool: PlayerRecord[] = store.players;

  if (filters.nationality) {
    const nat = foldText(filters.nationality)
      .replace(/^brazilian(s?)$/, 'brazil')
      .replace(/^brasil$/, 'brazil');
    const exact = store.playersByNationality.get(nat);
    if (exact) {
      pool = exact;
    } else {
      const folded = foldText(filters.nationality);
      pool = pool.filter((p) => foldText(p.nationality).includes(folded));
    }
  }
  if (filters.club) {
    const { key } = normalizeTeamName(filters.club);
    const byKey = key ? pool.filter((p) => p.clubKey === key) : [];
    if (byKey.length > 0) {
      pool = byKey;
    } else {
      const foldedClub = foldText(filters.club);
      pool = pool.filter((p) => {
        const pc = foldText(p.club);
        if (!pc) return false; // free agents never match a club query
        return pc.includes(foldedClub) || foldedClub.includes(pc);
      });
    }
  }
  if (filters.position) {
    const pos = filters.position.trim().toUpperCase();
    const groupMap: Record<string, string> = {
      FORWARD: 'Forward', 'FORWARDS': 'Forward', 'ATTACKER': 'Forward', 'ATTACKERS': 'Forward', 'STRIKER': 'Forward', 'STRIKERS': 'Forward', 'WINGER': 'Forward',
      MIDFIELDER: 'Midfielder', 'MIDFIELDERS': 'Midfielder', 'MF': 'Midfielder',
      DEFENDER: 'Defender', 'DEFENDERS': 'Defender', 'BACK': 'Defender', 'BACKS': 'Defender',
      GOALKEEPER: 'Goalkeeper', 'GOALKEEPERS': 'Goalkeeper', 'GK': 'Goalkeeper', 'KEEPER': 'Goalkeeper',
    };
    const group = groupMap[pos];
    pool = pool.filter((p) => (group ? p.positionGroup === group : p.position === pos));
  }
  if (filters.name) {
    const n = foldText(filters.name);
    pool = pool.filter((p) => foldText(p.name).includes(n));
  }
  if (filters.minOverall !== undefined) pool = pool.filter((p) => (p.overall ?? -1) >= filters.minOverall!);
  if (filters.minPotential !== undefined) pool = pool.filter((p) => (p.potential ?? -1) >= filters.minPotential!);
  if (filters.minAge !== undefined) pool = pool.filter((p) => (p.age ?? -1) >= filters.minAge!);
  if (filters.maxAge !== undefined) pool = pool.filter((p) => (p.age ?? 999) <= filters.maxAge!);

  const sortBy = filters.sortBy ?? 'overall';
  const order = filters.order ?? 'desc';
  const sorted = [...pool].sort((a, b) => {
    let cmp = 0;
    switch (sortBy) {
      case 'overall': cmp = (a.overall ?? -1) - (b.overall ?? -1); break;
      case 'potential': cmp = (a.potential ?? -1) - (b.potential ?? -1); break;
      case 'age': cmp = (a.age ?? -1) - (b.age ?? -1); break;
      case 'name': cmp = a.name.localeCompare(b.name); break;
      case 'club': cmp = a.club.localeCompare(b.club); break;
    }
    if (cmp === 0) cmp = a.name.localeCompare(b.name);
    return order === 'asc' ? cmp : -cmp;
  });

  const totalMatched = sorted.length;
  return {
    players: sorted.slice(0, limit),
    totalMatched,
    returned: Math.min(limit, totalMatched),
    note: totalMatched > limit ? `${totalMatched - limit} more players not shown (limit ${limit}).` : undefined,
  };
}

export interface ClubPlayerSummaryRow {
  club: string;
  clubKey: string;
  players: number;
  avgOverall: number;
  maxOverall: number;
  topPlayers: Array<{ name: string; overall: number; position: string }>;
}

/**
 * Aggregate player counts/ratings per club — e.g. "Brazilian players at
 * Brazilian clubs". When `brazilianClubsOnly` is set, only clubs that appear
 * in Brazilian domestic match data are kept.
 */
export function clubPlayerSummary(
  store: DataStore,
  opts: { nationality?: string; brazilianClubsOnly?: boolean; limit?: number } = {},
): ClubPlayerSummaryRow[] {
  let pool: PlayerRecord[] = store.players;
  if (opts.nationality) {
    const nat = foldText(opts.nationality).replace(/^brazilian(s?)$/, 'brazil').replace(/^brasil$/, 'brazil');
    pool = store.playersByNationality.get(nat) ?? [];
  }
  const byClub = new Map<string, PlayerRecord[]>();
  for (const p of pool) {
    if (!p.clubKey) continue;
    if (opts.brazilianClubsOnly && !store.brazilianClubKeys.has(p.clubKey)) continue;
    let l = byClub.get(p.clubKey);
    if (!l) {
      l = [];
      byClub.set(p.clubKey, l);
    }
    l.push(p);
  }
  const rows: ClubPlayerSummaryRow[] = [...byClub.entries()].map(([key, list]) => {
    const overalls = list.map((p) => p.overall).filter((o): o is number => o !== null);
    const avg = overalls.length > 0 ? overalls.reduce((a, b) => a + b, 0) / overalls.length : 0;
    const max = overalls.length > 0 ? Math.max(...overalls) : 0;
    const top = [...list]
      .sort((a, b) => (b.overall ?? -1) - (a.overall ?? -1))
      .slice(0, 3)
      .map((p) => ({ name: p.name, overall: p.overall ?? 0, position: p.position }));
    return {
      club: store.teamDisplayNames.get(key) ?? (key.charAt(0).toUpperCase() + key.slice(1)),
      clubKey: key,
      players: list.length,
      avgOverall: Math.round(avg * 10) / 10,
      maxOverall: max,
      topPlayers: top,
    };
  });
  rows.sort((a, b) => b.players - a.players || b.avgOverall - a.avgOverall);
  const limit = Math.min(Math.max(opts.limit ?? 30, 1), 200);
  return rows.slice(0, limit);
}

// ---------------------------------------------------------------------------
// Venue records
// ---------------------------------------------------------------------------

export interface VenueRecordRow {
  team: string;
  teamKey: string;
  record: RecordSummary;
}

/**
 * Rank teams by win rate at a given venue (e.g. "best away record"),
 * requiring a minimum number of matches.
 */
export function venueRecords(
  store: DataStore,
  venue: 'home' | 'away',
  opts: { minPlayed?: number; limit?: number; season?: number; competitionId?: CompetitionId } = {},
): VenueRecordRow[] {
  const minPlayed = opts.minPlayed ?? 10;
  const limit = Math.min(Math.max(opts.limit ?? 10, 1), 100);
  const rows: VenueRecordRow[] = [];
  for (const [key, list] of store.matchesByTeam) {
    let pool = list;
    if (opts.season !== undefined) pool = pool.filter((m) => m.season === opts.season);
    if (opts.competitionId) pool = pool.filter((m) => m.competitionId === opts.competitionId);
    const scoped = pool.filter((m) => (venue === 'home' ? m.homeTeamKey === key : m.awayTeamKey === key));
    const summary = emptySummary();
    let ok = 0;
    for (const m of scoped) if (accumulate(summary, m, key)) ok += 1;
    if (ok >= minPlayed) rows.push({ team: teamDisplayName(store, key), teamKey: key, record: summary });
  }
  rows.sort((a, b) => b.record.winRate - a.record.winRate || b.record.points - a.record.points || a.team.localeCompare(b.team));
  return rows.slice(0, limit);
}

// ---------------------------------------------------------------------------
// Derbies (traditional rivalries)
// ---------------------------------------------------------------------------

/** Traditional Brazilian rivalries (canonical team-key pairs). */
export const DERBY_PAIRS: Array<{ a: string; b: string; name: string }> = [
  { a: 'flamengo', b: 'fluminense', name: 'Fla-Flu' },
  { a: 'flamengo', b: 'vasco', name: 'Clássico dos Milhões' },
  { a: 'flamengo', b: 'botafogo', name: 'Botafogo x Flamengo' },
  { a: 'vasco', b: 'botafogo', name: 'Vasco x Botafogo' },
  { a: 'fluminense', b: 'vasco', name: 'Fluminense x Vasco' },
  { a: 'gremio', b: 'internacional', name: 'Grenal' },
  { a: 'cruzeiro', b: 'atletico-mg', name: 'Clássico Mineiro' },
  { a: 'sao paulo', b: 'corinthians', name: 'São Paulo x Corinthians' },
  { a: 'palmeiras', b: 'sao paulo', name: 'Palmeiras x São Paulo' },
  { a: 'bahia', b: 'vitoria', name: 'Clássico Baiano' },
];

/** Matches between traditional rivals. */
export function derbyMatches(
  store: DataStore,
  opts: { season?: number; competitionId?: CompetitionId; limit?: number } = {},
): Array<{ derby: string; matches: MatchRecord[] }> {
  const limit = Math.min(Math.max(opts.limit ?? 10, 1), 100);
  const out: { derby: string; matches: MatchRecord[] }[] = [];
  for (const pair of DERBY_PAIRS) {
    if (!store.matchesByTeam.has(pair.a) || !store.matchesByTeam.has(pair.b)) continue;
    let pool = store.matches;
    if (opts.competitionId) pool = store.matchesByCompetition.get(opts.competitionId) ?? [];
    if (opts.season !== undefined) pool = pool.filter((m) => m.season === opts.season);
    const matches = pool
      .filter(
        (m) =>
          (m.homeTeamKey === pair.a && m.awayTeamKey === pair.b) ||
          (m.homeTeamKey === pair.b && m.awayTeamKey === pair.a),
      )
      .sort((x, y) => (y.date ?? '').localeCompare(x.date ?? ''))
      .slice(0, limit);
    if (matches.length > 0) out.push({ derby: pair.name, matches });
  }
  return out;
}

// ---------------------------------------------------------------------------
// Misc
// ---------------------------------------------------------------------------

export { datasetInfo };
export type { DatasetInfo };