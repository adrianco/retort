/** Unified record types shared by every loader and query. */

export interface Match {
  id: string;
  date: Date | null;
  dateIso: string | null;
  homeTeam: string; // raw, as in source
  awayTeam: string;
  homeId: string; // canonical (normalizeTeam)
  awayId: string;
  homeGoals: number | null;
  awayGoals: number | null;
  competition: string; // canonical
  season: number | null;
  round: number | null;
  stage: string | null;
  source: string; // source file basename
  homeCorners?: number | null;
  awayCorners?: number | null;
  homeShots?: number | null;
  awayShots?: number | null;
  stadium?: string | null;
}

export interface Player {
  id: string;
  name: string;
  age: number | null;
  nationality: string | null;
  overall: number | null;
  potential: number | null;
  club: string | null;
  clubId: string; // canonical team id ('' when no club)
  position: string | null;
  jerseyNumber: number | null;
  height: string | null;
  weight: string | null;
  source: string;
}

export interface MatchQuery {
  team?: string;
  homeTeam?: string;
  awayTeam?: string;
  opponent?: string; // head-to-head: team + opponent
  competition?: string;
  season?: number;
  from?: string; // YYYY-MM-DD inclusive
  to?: string; // YYYY-MM-DD inclusive
  round?: number;
  stage?: string;
  limit?: number;
  offset?: number;
}

export interface TeamStats {
  team: string;
  teamId: string;
  competition: string | null;
  season: number | null;
  venue: "home" | "away" | "all";
  matches: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  winRate: number; // 0-100, 1 decimal
}

export interface StandingRow {
  rank: number;
  teamId: string;
  team: string; // most common raw display name
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  goalDifference: number;
  points: number;
}
