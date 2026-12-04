/** A single match from any of the match datasets, normalized to one shape. */
export interface Match {
  id: string;
  /** ISO date, YYYY-MM-DD */
  date: string;
  season: number;
  competition: string;
  round?: string;
  stage?: string;
  home: string;
  away: string;
  homeKey: string;
  awayKey: string;
  homeGoals: number;
  awayGoals: number;
  source: string;
}

export interface Player {
  id: string;
  name: string;
  age: number;
  nationality: string;
  overall: number;
  potential: number;
  club: string;
  position: string;
  jerseyNumber?: number;
  height?: string;
  weight?: string;
  preferredFoot?: string;
}
