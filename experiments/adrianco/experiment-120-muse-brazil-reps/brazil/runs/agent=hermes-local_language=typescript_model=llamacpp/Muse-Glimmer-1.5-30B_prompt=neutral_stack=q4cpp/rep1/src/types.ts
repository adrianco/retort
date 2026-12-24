export type SourceId =
  | "brasileirao" | "copa-do-brasil" | "libertadores" | "br-football" | "historico";

export interface Match {
  source: SourceId;
  /** Original competition label as found in the file. */
  competition: string;
  /** Canonical label: Brasileirão | Copa do Brasil | Copa Libertadores | Serie B | Serie C | ... */
  competitionCanonical: string;
  date: string | null; // ISO yyyy-mm-dd
  season: number | null;
  round: number | null;
  stage: string | null;
  homeTeam: string; awayTeam: string;
  homeKey: string; awayKey: string;
  homeGoals: number | null; awayGoals: number | null;
  stadium: string | null;
  // Extended stats (BR-Football only)
  homeCorners: number | null; awayCorners: number | null;
  homeAttacks: number | null; awayAttacks: number | null;
  homeShots: number | null; awayShots: number | null;
  halfTimeResult: string | null; fullTimeResult: string | null;
}

export interface Player {
  id: string; name: string; age: number | null; nationality: string;
  overall: number | null; potential: number | null; club: string;
  position: string; jerseyNumber: number | null;
  height: string; weight: string;
  skills: Record<string, number | null>;
}

export interface TeamStats {
  team: string; matches: number; wins: number; draws: number; losses: number;
  goalsFor: number; goalsAgainst: number; winRate: number; goalDifference: number;
}

export interface StandingRow extends TeamStats { points: number; position: number; }

export interface MatchQuery {
  team?: string; team2?: string; // both set = head-to-head
  homeTeam?: string; awayTeam?: string;
  competition?: string; season?: number;
  from?: string; to?: string; // ISO dates
  round?: number; stage?: string;
  limit?: number; offset?: number;
}
