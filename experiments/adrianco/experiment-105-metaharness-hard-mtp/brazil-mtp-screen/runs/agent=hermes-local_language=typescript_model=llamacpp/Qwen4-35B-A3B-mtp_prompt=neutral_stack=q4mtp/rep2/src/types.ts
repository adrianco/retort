/**
 * Core domain types for the Brazilian Soccer knowledge graph.
 *
 * The datastore unifies six heterogeneous Kaggle CSV sources into a single
 * entity-relationship model:
 *
 *   Competition 1—* Match *—2 Team
 *   Team        1—* Player (via club names, normalized)
 *
 * Matches are de-duplicated across overlapping sources (the same Brasileirão
 * fixture can appear in up to three files) and merged field-by-field so the
 * richest available data survives. Goal values of "NA"/"-" are kept as null
 * and excluded from aggregate statistics.
 */

/** Identifiers for the competition groups used for de-duplication. */
export type CompetitionId =
  | 'brasileirao-serie-a'
  | 'brasileirao-serie-b'
  | 'brasileirao-serie-c'
  | 'copa-do-brasil'
  | 'copa-libertadores';

/** Provenance of a (possibly merged) match record. */
export type MatchSource =
  | 'Brasileirao_Matches.csv'
  | 'Brazilian_Cup_Matches.csv'
  | 'Libertadores_Matches.csv'
  | 'BR-Football-Dataset.csv'
  | 'novo_campeonato_brasileiro.csv';

/** Extra match statistics available from BR-Football-Dataset.csv. */
export interface MatchStats {
  homeCorner: number | null;
  awayCorner: number | null;
  homeAttack: number | null;
  awayAttack: number | null;
  homeShots: number | null;
  awayShots: number | null;
  totalCorners: number | null;
  /** Half-time result from the home team's perspective. */
  htResult: 'WON' | 'DRAW' | 'LOST' | null;
  /** Full-time result from the home team's perspective. */
  atResult: 'WON' | 'DRAW' | 'LOST' | null;
}

/** A single match, possibly merged from several source files. */
export interface MatchRecord {
  /** Stable id derived from the primary source. */
  id: string;
  /** All source files this record was merged from. */
  sources: MatchSource[];
  competitionId: CompetitionId;
  /** Human readable competition name, e.g. "Brasileirão Série A". */
  competition: string;
  season: number | null;
  /** ISO date YYYY-MM-DD, or null when the source has no usable date. */
  date: string | null;
  /** Kick-off time HH:MM when available. */
  time: string | null;
  /** Round number (league/cup) or null. */
  round: string | null;
  /** Tournament stage (Libertadores: group stage, final, ...). */
  stage: string | null;
  /** Raw team names as they appear in the primary source. */
  homeTeam: string;
  awayTeam: string;
  /** Normalized (canonical) team keys used for matching. */
  homeTeamKey: string;
  awayTeamKey: string;
  homeState: string | null;
  awayState: string | null;
  /** Goals; null when the source records "NA"/"-". */
  homeGoals: number | null;
  awayGoals: number | null;
  /** Stadium name (historical dataset). */
  stadium: string | null;
  /** Winner derived from goals, or from the historical dataset's Vencedor column. */
  winner: 'home' | 'away' | 'draw' | null;
  stats: MatchStats | null;
}

/** Player attributes kept from the FIFA dataset (subset of 89 columns). */
export interface PlayerSkills {
  crossing: number | null;
  finishing: number | null;
  headingAccuracy: number | null;
  shortPassing: number | null;
  volleys: number | null;
  dribbling: number | null;
  curve: number | null;
  freeKickAccuracy: number | null;
  longPassing: number | null;
  ballControl: number | null;
  acceleration: number | null;
  sprintSpeed: number | null;
  agility: number | null;
  reactions: number | null;
  balance: number | null;
  shotPower: number | null;
  jumping: number | null;
  stamina: number | null;
  strength: number | null;
  longShots: number | null;
  aggression: number | null;
  interceptions: number | null;
  positioning: number | null;
  vision: number | null;
  penalties: number | null;
  composure: number | null;
}

/** Broad position groups derived from the FIFA position code. */
export type PositionGroup = 'Goalkeeper' | 'Defender' | 'Midfielder' | 'Forward' | 'Unknown';

/** A player from the FIFA database. */
export interface PlayerRecord {
  id: string;
  name: string;
  age: number | null;
  nationality: string;
  overall: number | null;
  potential: number | null;
  /** Raw club name as in the CSV. */
  club: string;
  /** Normalized club key (same normalizer as match teams). */
  clubKey: string;
  position: string;
  positionGroup: PositionGroup;
  jerseyNumber: string | null;
  height: string | null;
  weight: string | null;
  preferredFoot: string | null;
  skills: PlayerSkills | null;
}

/** Per-team row in a computed standings table. */
export interface StandingRow {
  teamKey: string;
  team: string;
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  goalDiff: number;
  points: number;
}

/** Win/draw/loss summary used by team statistics. */
export interface RecordSummary {
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  goalDiff: number;
  points: number;
  winRate: number;
}

/** Filters accepted by the match search query. */
export interface MatchFilter {
  /** Match any team (home or away) with this canonical key or raw name. */
  team?: string;
  homeTeam?: string;
  awayTeam?: string;
  competitionId?: CompetitionId;
  season?: number;
  dateFrom?: string;
  dateTo?: string;
  /** Sort order by date; default 'desc' (most recent first). */
  order?: 'asc' | 'desc';
  limit?: number;
  /**
   * 'finals' keeps only final-stage matches (Libertadores stage "final",
   * Copa do Brasil round 8); 'knockout' keeps all non-group-stage matches.
   * Applied before the limit so results are complete.
   */
  phase?: 'finals' | 'knockout';
}

/** Head-to-head summary between two teams. */
export interface HeadToHead {
  teamA: string;
  teamB: string;
  totalMatches: number;
  aWins: number;
  bWins: number;
  draws: number;
  goalsA: number;
  goalsB: number;
  matches: MatchRecord[];
}

/** Result of a natural-language routing decision. */
export interface RoutedAnswer {
  /** Which internal capability answered the question. */
  route: string;
  /** Human readable explanation of the routing decision. */
  explanation: string;
  /** Formatted answer text. */
  text: string;
}

/** Dataset overview exposed by the get_dataset_info tool. */
export interface DatasetInfo {
  files: Array<{
    file: string;
    competition: string;
    rows: number;
    seasonRange: string;
    dateRange: string;
  }>;
  totals: {
    matches: number;
    uniqueTeams: number;
    players: number;
    competitions: number;
  };
  notes: string[];
}