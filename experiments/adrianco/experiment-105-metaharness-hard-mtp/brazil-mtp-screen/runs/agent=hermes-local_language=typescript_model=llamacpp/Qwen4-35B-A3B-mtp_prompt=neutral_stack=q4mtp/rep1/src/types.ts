/**
 * Core domain types for the Brazilian Soccer MCP server.
 *
 * The datasets in data/kaggle/ use different schemas, team-naming conventions
 * and date formats. Everything is normalised into a small set of shared
 * record types here so that the query layer can work uniformly across files.
 */

/** Identifiers for the source CSV files that contain match data. */
export type SourceFileId =
  | 'brasileirao' // Brasileirao_Matches.csv (2012-2022, dedicated Brasileirao file)
  | 'cup' // Brazilian_Cup_Matches.csv (Copa do Brasil 2012-2021)
  | 'libertadores' // Libertadores_Matches.csv (Copa Libertadores 2013-2022)
  | 'brfootball' // BR-Football-Dataset.csv (Serie A/B/C + Copa do Brasil 2014-2023)
  | 'historic'; // novo_campeonato_brasileiro.csv (Brasileirao 2003-2019)

/** Competition families used to group matches across files. */
export type CompetitionFamily =
  | 'brasileirao'
  | 'copa-do-brasil'
  | 'libertadores'
  | 'serie-b'
  | 'serie-c';

/** A team reference: the raw name as found in the data plus normalised form. */
export interface TeamRef {
  /** Name exactly as it appears in the source file. */
  raw: string;
  /** Cleaned display name (parenthetical annotations removed). */
  display: string;
  /** Canonical normalised key used for matching (see normalize.ts). */
  key: string;
  /** State/region code when one could be extracted (e.g. "sp", "rj"), else null. */
  state: string | null;
}

/** Extra match statistics available only in BR-Football-Dataset.csv. */
export interface MatchStats {
  homeCorner?: number;
  awayCorner?: number;
  homeAttack?: number;
  awayAttack?: number;
  homeShots?: number;
  awayShots?: number;
  totalCorners?: number;
  htResult?: string;
  atResult?: string;
}

/** A single match, normalised across all five match-data files. */
export interface MatchRecord {
  /** Unique row id: "<source>:<row number>". */
  id: string;
  /** File this record came from. */
  source: SourceFileId;
  /** Display competition name (e.g. "Brasileirao Serie A", "Copa do Brasil"). */
  competition: string;
  /** Competition family for cross-file grouping. */
  family: CompetitionFamily;
  /** ISO date "YYYY-MM-DD" or null when the date is missing/unparseable. */
  date: string | null;
  /** Kick-off time "HH:MM" or null. */
  time: string | null;
  /** Season year or null (e.g. Libertadores rows with season "NA"). */
  season: number | null;
  /** Round number as a string (cup/league rounds), or null. */
  round: string | null;
  /** Tournament stage (Libertadores: group stage, final, ...), or null. */
  stage: string | null;
  home: TeamRef;
  away: TeamRef;
  /** Goals scored; null when the result is unavailable ("NA"/"-" in source). */
  homeGoals: number | null;
  awayGoals: number | null;
  /** Stadium (historic dataset "Arena"), or null. */
  venue: string | null;
  /** Declared winner from the historic dataset ("Mandante"/"Visitante"/"Empate"). */
  declaredWinner: string | null;
  /** Corner/attack/shot statistics (BR-Football dataset only), or null. */
  stats: MatchStats | null;
  /** The original CSV row, kept for transparency. */
  raw: Record<string, string>;
}

/** Playing-position groups derived from FIFA position codes. */
export type PositionFamily = 'GK' | 'DF' | 'MF' | 'FW';

/** A player from the FIFA database (fifa_data.csv). */
export interface PlayerRecord {
  id: string;
  name: string;
  /** Lowercased, accent-stripped name for fuzzy search. */
  nameKey: string;
  age: number | null;
  nationality: string;
  overall: number;
  potential: number;
  club: string;
  /** Normalised club key (same normalisation as teams). */
  clubKey: string;
  position: string;
  positionFamily: PositionFamily;
  jerseyNumber: string;
  height: string;
  weight: string;
  value: string;
  wage: string;
  preferredFoot: string;
  joined: string;
  contractUntil: string;
  /** Named skill ratings (Finishing, Dribbling, ...). */
  skills: Record<string, number>;
  /** Position suitability ratings parsed from "88+2" style cells. */
  positionRatings: Record<string, number>;
  raw: Record<string, string>;
}

/** One row of a computed league table. */
export interface StandingRow {
  rank: number;
  teamKey: string;
  team: string;
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  goalDifference: number;
  points: number;
}

/** Win/draw/loss record for a team over some scope. */
export interface RecordSummary {
  matches: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  /** wins / matches, 0 when no matches. */
  winRate: number;
  /** Matches excluded because the result was unavailable in the source data. */
  unavailableResults: number;
}

/** Description of one source CSV file, for the data-overview tool. */
export interface DataSourceInfo {
  id: SourceFileId | 'fifa';
  file: string;
  label: string;
  description: string;
  license: string;
  rows: number;
  columns: string[];
  seasons: string;
  notes: string[];
}