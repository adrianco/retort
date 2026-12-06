/**
 * Shared domain types for the Brazilian Soccer MCP server.
 *
 * The data layer loads six CSV datasets (five match files + the FIFA player
 * database) and normalizes them into the unified `Match` and `Player` models
 * defined here. All query modules operate exclusively on these types.
 */

/** Canonical competition identifiers used across datasets. */
export type CompetitionId =
  | 'brasileirao'
  | 'copa_do_brasil'
  | 'copa_libertadores'
  | 'serie_b'
  | 'serie_c';

/** Human-readable labels for canonical competitions. */
export const COMPETITION_LABELS: Record<CompetitionId, string> = {
  brasileirao: 'Brasileirão (Série A)',
  copa_do_brasil: 'Copa do Brasil',
  copa_libertadores: 'Copa Libertadores',
  serie_b: 'Série B',
  serie_c: 'Série C',
};

/** Label lookup tolerant of raw strings (falls back to the input). */
export function competitionLabel(id: string): string {
  return (COMPETITION_LABELS as Record<string, string>)[id] ?? id;
}

/** A team as referenced by a match (home or away side). */
export interface TeamRef {
  /** The raw string exactly as it appears in the source CSV. */
  raw: string;
  /** Cleaned display name (accents preserved, parentheticals removed). */
  name: string;
  /** Canonical club name when resolved through the team registry, else null. */
  canonical: string | null;
  /** Brazilian state (UF) when extractable from the raw name or a hint. */
  state: string | null;
  /** Accent-folded, punctuation-free core name used for matching. */
  core: string;
  /** Stable identity key: canonical name when known, else `core|state`. */
  key: string;
}

/** Extended match statistics available from the BR-Football dataset. */
export interface MatchStats {
  homeCorners?: number;
  awayCorners?: number;
  totalCorners?: number;
  homeAttacks?: number;
  awayAttacks?: number;
  homeShots?: number;
  awayShots?: number;
  halftimeResult?: string;
  fulltimeResult?: string;
}

/** A single match, normalized across all source datasets. */
export interface Match {
  /** Stable identifier: `<sourceFile>#<rowIndex>`. */
  id: string;
  /** Canonical competition id. */
  competition: CompetitionId;
  /** Source CSV file this record came from. */
  source: string;
  /** Season year (e.g. "2019"); null when the source does not provide one. */
  season: string | null;
  /** ISO date `YYYY-MM-DD` when parseable, else null. */
  date: string | null;
  /** ISO datetime `YYYY-MM-DDTHH:MM:SS` when a time is available, else null. */
  dateTime: string | null;
  /** Matchday / cup round as provided by the source, else null. */
  round: string | null;
  /** Tournament stage (Libertadores: group stage, final, ...), else null. */
  stage: string | null;
  home: TeamRef;
  away: TeamRef;
  homeGoals: number;
  awayGoals: number;
  /** 'home' | 'away' | 'draw' derived from the scoreline. */
  winner: 'home' | 'away' | 'draw';
  /** Venue stadium when provided (novo_campeonato dataset). */
  stadium: string | null;
  /** Extended statistics when the source provides them. */
  stats?: MatchStats;
  /** Original CSV row, kept for transparency. */
  raw: Record<string, string>;
}

/** Playing-position groups derived from FIFA position codes. */
export type PositionGroup = 'GK' | 'DF' | 'MF' | 'FW';

/** A player from the FIFA database. */
export interface Player {
  id: string;
  name: string;
  /** Accent-folded lowercased name used for search. */
  nameKey: string;
  age: number | null;
  nationality: string;
  overall: number | null;
  potential: number | null;
  club: string;
  /** Resolved club identity (canonical name when the club is a known BR club). */
  clubKey: string;
  clubCanonical: string | null;
  position: string;
  positionGroup: PositionGroup | null;
  jerseyNumber: string | null;
  height: string | null;
  weight: string | null;
  preferredFoot: string | null;
  value: string | null;
  wage: string | null;
  internationalReputation: number | null;
  skillMoves: number | null;
  weakFoot: number | null;
  raw: Record<string, string>;
}

/** Metadata about one loaded CSV dataset. */
export interface DatasetInfo {
  file: string;
  description: string;
  rows: number;
  columns: string[];
  seasons: string[];
  competitions: string[];
  license: string;
  source: string;
}

/** Win/draw/loss record for one team perspective. */
export interface TeamRecord {
  team: string;
  matches: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  goalDiff: number;
  points: number;
  winRate: number;
}

/** One row of a computed league table. */
export interface StandingsRow extends TeamRecord {
  rank: number;
}

/** Head-to-head result between two clubs. */
export interface HeadToHeadResult {
  teamA: string;
  teamB: string;
  totalMatches: number;
  teamAWins: number;
  teamBWins: number;
  draws: number;
  teamAGoals: number;
  teamBGoals: number;
  matches: Match[];
}

/** Filters accepted by match search. */
export interface MatchFilters {
  /** Match any team whose normalized name matches this (home or away). */
  team?: string;
  /** Require the opposing side to match this. */
  opponent?: string;
  competition?: CompetitionId | string;
  season?: string;
  dateFrom?: string;
  dateTo?: string;
  /** Source CSV file name filter. */
  source?: string;
  /** Cup round filter (e.g. "8" for Copa do Brasil final). */
  round?: string;
  /** Stage filter (e.g. "final"). */
  stage?: string;
  limit?: number;
}

/** Filters accepted by player search. */
export interface PlayerFilters {
  name?: string;
  nationality?: string;
  club?: string;
  position?: string;
  positionGroup?: PositionGroup | string;
  minOverall?: number;
  sort?: 'overall' | 'potential' | 'name' | 'age';
  limit?: number;
}
