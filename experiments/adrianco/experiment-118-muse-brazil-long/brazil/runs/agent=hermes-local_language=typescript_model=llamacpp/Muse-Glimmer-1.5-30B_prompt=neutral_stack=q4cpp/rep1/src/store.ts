import type { Match, Player } from "./loaders.js";
import { normalizeText, competitionMatches, positionInGroup } from "./normalize.js";

export interface MatchFilter {
  team?: string; opponent?: string; competition?: string; season?: number;
  from?: string; to?: string; limit?: number; sort?: "asc" | "desc";
}
export interface TeamStats {
  team: string; competition: string | null; season: number | null; venue: "home" | "away" | "all";
  matches: number; wins: number; draws: number; losses: number;
  goalsFor: number; goalsAgainst: number; winRate: number; points: number;
}
export interface StandingRow { team: string; played: number; wins: number; draws: number; losses: number; goalsFor: number; goalsAgainst: number; goalDifference: number; points: number; }

export const RIVAL_PAIRS: [string, string][] = [
  ["Flamengo", "Fluminense"], ["Corinthians", "Palmeiras"], ["São Paulo", "Corinthians"],
  ["Atlético Mineiro", "Cruzeiro"], ["Grêmio", "Internacional"], ["Athletico Paranaense", "Coritiba"],
  ["Vasco", "Fluminense"], ["Santos", "Palmeiras"], ["Flamengo", "Vasco"], ["Bahia", "Vitória"],
  ["Sport", "Náutico"], ["Chapecoense", "Avaí"],
];
const rivalSet = new Set(RIVAL_PAIRS.flatMap(([a, b]) => [normalizeText(a) + "|" + normalizeText(b), normalizeText(b) + "|" + normalizeText(a)]));
export function isDerby(a: Match["homeKey"], b: Match["awayKey"]): boolean { return rivalSet.has(a + "|" + b); }

export class SoccerStore {
  constructor(public matches: Match[], public players: Player[]) {}
  get teams(): string[] {
    const seen = new Map<string, string>();
    for (const m of this.matches) { seen.set(m.homeKey, m.homeTeam); seen.set(m.awayKey, m.awayTeam); }
    return [...seen.values()].sort((a, b) => a.localeCompare(b, "pt-BR"));
  }
  private matchFilter(f: MatchFilter): Match[] {
    const tk = f.team ? normalizeText(f.team) : null;
    const ok = f.opponent ? normalizeText(f.opponent) : null;
    return this.matches.filter(m => {
      if (m.homeGoal === null || m.awayGoal === null) return false;
      if (tk && !(m.homeKey === tk || m.awayKey === tk)) return false;
      if (ok && !(m.homeKey === ok || m.awayKey === ok)) return false;
      if (f.competition && !competitionMatches(m.competition, f.competition)) return false;
      if (f.season != null && m.season !== f.season) return false;
      if (f.from && (m.date === null || m.date < f.from)) return false;
      if (f.to && (m.date === null || m.date > f.to)) return false;
      return true;
    });
  }
  searchMatches(f: MatchFilter): Match[] {
    let out = this.matchFilter(f);
    out = f.sort === "asc" ? out : [...out].reverse();
    return f.limit ? out.slice(0, f.limit) : out;
  }
  headToHead(a: string, b: string, opts: Omit<MatchFilter, "team" | "opponent"> = {}): { matches: Match[]; aWins: number; bWins: number; draws: number; aGoals: number; bGoals: number } {
    const ak = normalizeText(a), bk = normalizeText(b);
    const matches = this.matches.filter(m =>
      ((m.homeKey === ak && m.awayKey === bk) || (m.homeKey === bk && m.awayKey === ak)) &&
      m.homeGoal !== null && m.awayGoal !== null &&
      (!opts.competition || competitionMatches(m.competition, opts.competition)) &&
      (opts.season == null || m.season === opts.season) &&
      (!opts.from || (m.date !== null && m.date >= opts.from)) &&
      (!opts.to || (m.date !== null && m.date <= opts.to)));
    let aWins = 0, bWins = 0, draws = 0, aGoals = 0, bGoals = 0;
    for (const m of matches) {
      const aIsHome = m.homeKey === ak;
      aGoals += aIsHome ? m.homeGoal! : m.awayGoal!;
      bGoals += aIsHome ? m.awayGoal! : m.homeGoal!;
      if (m.homeGoal === m.awayGoal) draws++;
      else if ((aIsHome && m.homeGoal! > m.awayGoal!) || (!aIsHome && m.awayGoal! > m.homeGoal!)) aWins++;
      else bWins++;
    }
    return { matches: matches.sort((x, y) => (x.date ?? "").localeCompare(y.date ?? "")), aWins, bWins, draws, aGoals, bGoals };
  }
  lastMatchBetween(a: string, b: string): Match | null {
    const { matches } = this.headToHead(a, b);
    return matches.length ? matches[matches.length - 1] : null;
  }
  teamStats(team: string, opts: { competition?: string; season?: number; venue?: "home" | "away" | "all" } = {}): TeamStats {
    const k = normalizeText(team); const venue = opts.venue ?? "all";
    const disp = this.matches.find(m => m.homeKey === k)?.homeTeam ?? this.matches.find(m => m.awayKey === k)?.awayTeam ?? team;
    const s: TeamStats = { team: disp, competition: opts.competition ?? null, season: opts.season ?? null, venue,
      matches: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, winRate: 0, points: 0 };
    for (const m of this.matches) {
      if (m.homeGoal === null || m.awayGoal === null) continue;
      const isHome = m.homeKey === k, isAway = m.awayKey === k;
      if (!isHome && !isAway) continue;
      if (venue === "home" && !isHome) continue;
      if (venue === "away" && !isAway) continue;
      if (opts.competition && !competitionMatches(m.competition, opts.competition)) continue;
      if (opts.season != null && m.season !== opts.season) continue;
      const gf = isHome ? m.homeGoal : m.awayGoal, ga = isHome ? m.awayGoal : m.homeGoal;
      s.matches++; s.goalsFor += gf; s.goalsAgainst += ga;
      if (gf > ga) { s.wins++; s.points += 3; } else if (gf === ga) { s.draws++; s.points += 1; } else s.losses++;
    }
    s.winRate = s.matches ? s.wins / s.matches : 0;
    return s;
  }
  standings(competition: string, season: number): StandingRow[] {
    const table = new Map<string, StandingRow>();
    for (const m of this.matches) {
      if (m.homeGoal === null || m.awayGoal === null || m.season !== season || !competitionMatches(m.competition, competition)) continue;
      const get = (key: string, disp: string) => table.get(key) ?? (table.set(key, { team: disp, played: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, goalDifference: 0, points: 0 }).get(key)!);
      const h = get(m.homeKey, m.homeTeam), a = get(m.awayKey, m.awayTeam);
      h.played++; a.played++; h.goalsFor += m.homeGoal; h.goalsAgainst += m.awayGoal; a.goalsFor += m.awayGoal; a.goalsAgainst += m.homeGoal;
      if (m.homeGoal > m.awayGoal) { h.wins++; a.losses++; h.points += 3; }
      else if (m.homeGoal < m.awayGoal) { a.wins++; h.losses++; a.points += 3; }
      else { h.draws++; a.draws++; h.points++; a.points++; }
    }
    return [...table.values()].map(r => ({ ...r, goalDifference: r.goalsFor - r.goalsAgainst }))
      .sort((a, b) => b.points - a.points || b.goalDifference - a.goalDifference || b.goalsFor - a.goalsFor || a.team.localeCompare(b.team, "pt-BR"));
  }
  biggestWins(opts: { competition?: string; season?: number; limit?: number } = {}): Match[] {
    return this.matches.filter(m => m.homeGoal !== null && m.awayGoal !== null
      && (!opts.competition || competitionMatches(m.competition, opts.competition))
      && (opts.season == null || m.season === opts.season))
      .sort((a, b) => Math.abs(b.homeGoal! - b.awayGoal!) - Math.abs(a.homeGoal! - a.awayGoal!) || (a.date ?? "").localeCompare(b.date ?? ""))
      .slice(0, opts.limit ?? 10);
  }
  competitionStats(competition?: string, season?: number) {
    const ms = this.matches.filter(m => m.homeGoal !== null && m.awayGoal !== null
      && (!competition || competitionMatches(m.competition, competition)) && (season == null || m.season === season));
    const totalGoals = ms.reduce((s, m) => s + m.homeGoal! + m.awayGoal!, 0);
    const homeWins = ms.filter(m => m.homeGoal! > m.awayGoal!).length;
    const awayWins = ms.filter(m => m.awayGoal! > m.homeGoal!).length;
    return { matches: ms.length, totalGoals, averageGoalsPerMatch: ms.length ? totalGoals / ms.length : 0,
      homeWins, awayWins, draws: ms.length - homeWins - awayWins,
      homeWinRate: ms.length ? homeWins / ms.length : 0, awayWinRate: ms.length ? awayWins / ms.length : 0 };
  }
  topScoringTeam(competition: string, season: number): { team: string; goals: number } | null {
    const rows = this.standings(competition, season);
    return rows.length ? { team: rows.reduce((a, b) => b.goalsFor > a.goalsFor ? b : a).team, goals: rows.reduce((a, b) => b.goalsFor > a.goalsFor ? b : a).goalsFor } : null;
  }
  competitionsForTeam(team: string): string[] {
    const k = normalizeText(team);
    return [...new Set(this.matches.filter(m => m.homeKey === k || m.awayKey === k).map(m => m.competition))].sort();
  }
  derbies(opts: { season?: number; limit?: number } = {}): Match[] {
    return this.matches.filter(m => isDerby(m.homeKey, m.awayKey) && m.homeGoal !== null && m.awayGoal !== null
      && (opts.season == null || m.season === opts.season))
      .sort((a, b) => (a.date ?? "").localeCompare(b.date ?? "")).slice(0, opts.limit ?? 50);
  }
  seasonComparison(a: number, b: number, competition?: string) {
    return { [`${a}`]: this.competitionStats(competition, a), [`${b}`]: this.competitionStats(competition, b) };
  }
  searchPlayers(f: { name?: string; nationality?: string; club?: string; position?: string; positionGroup?: string; minOverall?: number; limit?: number }): Player[] {
    let out = this.players.filter(p => {
      if (f.name && !normalizeText(p.name).includes(normalizeText(f.name))) return false;
      if (f.nationality && normalizeText(p.nationality ?? "") !== normalizeText(f.nationality)) return false;
      if (f.club && !normalizeText(p.club ?? "").includes(normalizeText(f.club))) return false;
      if (f.position && p.position !== f.position.toUpperCase()) return false;
      if (f.positionGroup && !positionInGroup(p.position ?? "", f.positionGroup)) return false;
      if (f.minOverall != null && (p.overall ?? -1) < f.minOverall) return false;
      return true;
    });
    out.sort((x, y) => (y.overall ?? 0) - (x.overall ?? 0));
    return f.limit ? out.slice(0, f.limit) : out;
  }
  bestAwayRecord(competition?: string, season?: number): { team: string; winRate: number; matches: number; wins: number } | null {
    const rows = [...new Set(this.matches.map(m => m.awayTeam))].map(t => this.teamStats(t, { competition, season, venue: "away" }))
      .filter(r => r.matches >= 5).sort((a, b) => b.winRate - a.winRate || b.wins - a.wins);
    return rows[0] ? { team: rows[0].team, winRate: rows[0].winRate, matches: rows[0].matches, wins: rows[0].wins } : null;
  }
}
