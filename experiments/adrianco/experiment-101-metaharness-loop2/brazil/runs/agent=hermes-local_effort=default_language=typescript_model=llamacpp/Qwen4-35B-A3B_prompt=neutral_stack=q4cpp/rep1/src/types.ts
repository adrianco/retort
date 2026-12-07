/**
 * Shared domain types for the Brazilian Soccer MCP server.
 *
 * All datasets are mapped into these unified shapes so queries never need to
 * know which CSV a record came from.
 */

export type Competition = "brasileirao" | "copa_do_brasil" | "libertadores" | "extended";

export interface Match {
  id: string;
  competition: Competition;
  /** Original competition/tournament label from the source file, if any. */
  competitionLabel?: string;
  /** ISO date YYYY-MM-DD, or null if unparseable. */
  date: string | null;
  /** Kick-off time HH:MM if present. */
  time: string | null;
  season: number | null;
  round: string | null;
  stage: string | null;
  homeTeam: string;
  awayTeam: string;
  homeGoals: number | null;
  awayGoals: number | null;
  homeState?: string | null;
  awayState?: string | null;
  venue?: string | null;
  sourceFile: string;
  /** Extra stats from the extended dataset (corners, shots, attacks...). */
  extra?: Record<string, number | string | null>;
}

export interface Player {
  id: number | null;
  name: string;
  age: number | null;
  nationality: string;
  overall: number | null;
  potential: number | null;
  club: string;
  position: string;
  jerseyNumber: number | null;
  height: string;
  weight: string;
  value: string;
  wage: string;
  preferredFoot: string;
  skillMoves: number | null;
  weakFoot: number | null;
  internationalReputation: number | null;
}

export interface MatchStats {
  matches: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  winRate: number;
}

export interface HeadToHead {
  teamA: string;
  teamB: string;
  matches: Match[];
  teamAWins: number;
  teamBWins: number;
  draws: number;
}

export interface StandingRow {
  rank: number;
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