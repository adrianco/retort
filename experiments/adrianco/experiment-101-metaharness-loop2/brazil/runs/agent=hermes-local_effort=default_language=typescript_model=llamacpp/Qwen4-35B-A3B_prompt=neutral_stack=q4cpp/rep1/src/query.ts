/**
 * QueryEngine: the read-side API over DataStore.
 *
 * Implements the five capability categories from the spec:
 *   1. Match queries (by team / date range / competition / season)
 *   2. Team queries (records, goals, home/away splits, top scorers by team)
 *   3. Player queries (name search, nationality, club, ratings)
 *   4. Competition queries (calculated standings, seasons)
 *   5. Statistical analysis (goals averages, home/away records, big wins, H2H)
 *
 * Every method returns plain JSON-serializable objects so MCP tool handlers
 * can return them directly.
 */

import { teamMatches, normalizeTeamName, normalizeDate } from "./normalize.js";
import type { DataStore } from "./store.js";
import type { Competition, HeadToHead, Match, MatchStats, Player, StandingRow } from "./types.js";

export interface MatchFilter {
  team?: string;
  homeTeam?: string;
  awayTeam?: string;
  competition?: Competition | string;
  season?: number;
  round?: string;
  dateFrom?: string;
  dateTo?: string;
  limit?: number;
}

export interface TeamStatsOptions {
  season?: number;
  competition?: Competition | string;
  venue?: "home" | "away";
}

export interface PlayerFilter {
  name?: string;
  nationality?: string;
  club?: string;
  position?: string;
  minOverall?: number;
  sortBy?: "overall" | "potential" | "name" | "age";
  limit?: number;
}

function matchOutcome(m: Match, perspective: "home" | "away"): "win" | "draw" | "loss" {
  const hg = m.homeGoals ?? 0;
  const ag = m.awayGoals ?? 0;
  if (hg === ag) return "draw";
  const perspectiveWon = perspective === "home" ? hg > ag : ag > hg;
  return perspectiveWon ? "win" : "loss";
}

function sortMatches(matches: Match[]): Match[] {
  return [...matches].sort((a, b) => {
    const da = a.date ?? "";
    const db = b.date ?? "";
    if (da !== db) return da < db ? 1 : -1; // newest first
    return (a.season ?? 0) - (b.season ?? 0);
  });
}

export class QueryEngine {
  constructor(private store: DataStore) {}

  get dataset(): DataStore {
    return this.store;
  }

  // ---- 1. Match queries -------------------------------------------------

  findMatches(filter: MatchFilter = {}): Match[] {
    let matches: Match[];
    if (filter.team || filter.homeTeam || filter.awayTeam) {
      const pool = new Set<Match>();
      const add = (list: Match[]) => list.forEach((m) => pool.add(m));
      if (filter.team) add(this.store.getMatchesForTeam(filter.team));
      if (filter.homeTeam) {
        add(this.store.matches.filter((m) => teamMatches(m.homeTeam, filter.homeTeam!)));
      }
      if (filter.awayTeam) {
        add(this.store.matches.filter((m) => teamMatches(m.awayTeam, filter.awayTeam!)));
      }
      matches = [...pool];
    } else {
      matches = this.store.matches;
    }

    if (filter.competition) {
      const c = String(filter.competition).toLowerCase();
      matches = matches.filter((m) => {
        if (m.competition === c) return true;
        if (m.competition === "extended" && m.competitionLabel) {
          const label = m.competitionLabel.toLowerCase();
          if (c.includes("serie a") || c === "brasileirao" || c === "brasileirão") return label.includes("serie a");
          if (c.includes("serie b")) return label.includes("serie b");
          if (c.includes("serie c")) return label.includes("serie c");
          if (c.includes("cup") || c.includes("copa")) return label.includes("copa do brasil");
        }
        return false;
      });
    }
    if (filter.season !== undefined) matches = matches.filter((m) => m.season === filter.season);
    if (filter.round) {
      const r = String(filter.round).toLowerCase();
      matches = matches.filter((m) => (m.round ?? "").toLowerCase().includes(r));
    }
    if (filter.dateFrom) {
      const from = normalizeDate(filter.dateFrom);
      if (from) matches = matches.filter((m) => m.date !== null && m.date >= from);
    }
    if (filter.dateTo) {
      const to = normalizeDate(filter.dateTo);
      if (to) matches = matches.filter((m) => m.date !== null && m.date <= to);
    }

    matches = sortMatches(matches);
    if (filter.limit && filter.limit > 0) matches = matches.slice(0, filter.limit);
    return matches;
  }

  /** Most recent match between two specific teams (either venue order). */
  lastMeeting(teamA: string, teamB: string): Match | null {
    const candidates = this.store.getMatchesForTeam(teamA).filter((m) => this.isBetween(m, teamA, teamB));
    if (candidates.length === 0) return null;
    return sortMatches(candidates)[0];
  }

  private isBetween(m: Match, a: string, b: string): boolean {
    const homeA = teamMatches(m.homeTeam, a);
    const awayA = teamMatches(m.awayTeam, a);
    const homeB = teamMatches(m.homeTeam, b);
    const awayB = teamMatches(m.awayTeam, b);
    return (homeA && awayB) || (awayA && homeB);
  }

  headToHead(teamA: string, teamB: string, competition?: Competition | string): HeadToHead {
    let matches = this.store.getMatchesForTeam(teamA).filter((m) => this.isBetween(m, teamA, teamB));
    if (competition) {
      const c = String(competition).toLowerCase();
      matches = matches.filter((m) => m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c)));
    }
    let teamAWins = 0, teamBWins = 0, draws = 0;
    for (const m of matches) {
      const aIsHome = teamMatches(m.homeTeam, teamA);
      const hg = m.homeGoals ?? 0, ag = m.awayGoals ?? 0;
      if (hg === ag) { draws++; continue; }
      const aWon = aIsHome ? hg > ag : ag > hg;
      if (aWon) teamAWins++;
      else teamBWins++;
    }
    return { teamA, teamB, matches: sortMatches(matches), teamAWins, teamBWins, draws };
  }

  // ---- 2. Team queries --------------------------------------------------

  teamStats(team: string, opts: TeamStatsOptions = {}): MatchStats & { team: string; filters: TeamStatsOptions } {
    let matches = this.store.getMatchesForTeam(team);
    if (opts.season !== undefined) matches = matches.filter((m) => m.season === opts.season);
    if (opts.competition) {
      const c = String(opts.competition).toLowerCase();
      matches = matches.filter((m) => m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c)));
    }

    let wins = 0, draws = 0, losses = 0, goalsFor = 0, goalsAgainst = 0;
    for (const m of matches) {
      const perspective: "home" | "away" = teamMatches(m.homeTeam, team) ? "home" : "away";
      if (opts.venue && perspective !== opts.venue) continue;
      const hg = m.homeGoals ?? 0, ag = m.awayGoals ?? 0;
      const outcome = matchOutcome(m, perspective);
      if (outcome === "win") wins++;
      else if (outcome === "draw") draws++;
      else losses++;
      if (perspective === "home") { goalsFor += hg; goalsAgainst += ag; }
      else { goalsFor += ag; goalsAgainst += hg; }
    }
    const n = wins + draws + losses;
    return {
      team,
      matches: n,
      wins,
      draws,
      losses,
      goalsFor,
      goalsAgainst,
      winRate: n > 0 ? Math.round((wins / n) * 1000) / 10 : 0,
      filters: opts,
    };
  }

  /** Ranked teams by goals scored in a competition+season. */
  topScoringTeams(competition: Competition | string, season?: number, limit = 10): Array<{ team: string; goals: number; matches: number }> {
    const scores = new Map<string, { goals: number; matches: number }>();
    const c = String(competition).toLowerCase();
    for (const m of this.store.matches) {
      const inComp = m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c));
      if (!inComp) continue;
      if (season !== undefined && m.season !== season) continue;
      for (const team of [m.homeTeam, m.awayTeam]) {
        const key = normalizeTeamName(team);
        if (!key) continue;
        const e = scores.get(key) ?? { goals: 0, matches: 0 };
        e.goals += (teamMatches(m.homeTeam, team) ? m.homeGoals ?? 0 : m.awayGoals ?? 0);
        e.matches += 1;
        scores.set(key, e);
      }
    }
    return [...scores.entries()]
      .map(([team, e]) => ({ team, goals: e.goals, matches: e.matches }))
      .sort((a, b) => b.goals - a.goals || a.team.localeCompare(b.team))
      .slice(0, limit);
  }

  /** Competitions a team has appeared in (from all match files). */
  competitionsForTeam(team: string): string[] {
    const set = new Set<string>();
    for (const m of this.store.getMatchesForTeam(team)) {
      if (m.competition === "extended" && m.competitionLabel) set.add(m.competitionLabel);
      else set.add(m.competitionLabel ?? m.competition);
    }
    return [...set].sort();
  }

  // ---- 3. Player queries ------------------------------------------------

  findPlayers(filter: PlayerFilter = {}): Player[] {
    let players = this.store.players;
    if (filter.name) {
      const q = filter.name.toLowerCase();
      players = players.filter((p) => p.name.toLowerCase().includes(q));
    }
    if (filter.nationality) {
      const q = filter.nationality.toLowerCase();
      players = players.filter((p) => p.nationality.toLowerCase().includes(q));
    }
    if (filter.club) {
      const q = filter.club.toLowerCase();
      players = players.filter((p) => p.club.toLowerCase().includes(q));
    }
    if (filter.position) {
      const q = filter.position.toLowerCase();
      players = players.filter((p) => p.position.toLowerCase().includes(q));
    }
    if (filter.minOverall !== undefined) {
      const min = filter.minOverall;
      players = players.filter((p) => (p.overall ?? 0) >= min);
    }
    const sortBy = filter.sortBy ?? "overall";
    players = [...players].sort((a, b) => {
      if (sortBy === "name") return a.name.localeCompare(b.name);
      if (sortBy === "age") return (a.age ?? 0) - (b.age ?? 0);
      const av = sortBy === "potential" ? a.potential ?? 0 : a.overall ?? 0;
      const bv = sortBy === "potential" ? b.potential ?? 0 : b.overall ?? 0;
      return bv - av || a.name.localeCompare(b.name);
    });
    if (filter.limit && filter.limit > 0) players = players.slice(0, filter.limit);
    return players;
  }

  /** Player counts and average ratings grouped by club (optionally filtered). */
  playersByClub(filter: { nationality?: string; minOverall?: number } = {}, limit = 20): Array<{ club: string; players: number; avgOverall: number }> {
    let players = this.store.players;
    if (filter.nationality) {
      const q = filter.nationality.toLowerCase();
      players = players.filter((p) => p.nationality.toLowerCase().includes(q));
    }
    if (filter.minOverall !== undefined) players = players.filter((p) => (p.overall ?? 0) >= filter.minOverall!);
    const groups = new Map<string, { count: number; sum: number }>();
    for (const p of players) {
      const club = p.club || "(unknown)";
      const g = groups.get(club) ?? { count: 0, sum: 0 };
      g.count++;
      g.sum += p.overall ?? 0;
      groups.set(club, g);
    }
    return [...groups.entries()]
      .map(([club, g]) => ({ club, players: g.count, avgOverall: Math.round((g.sum / g.count) * 10) / 10 }))
      .sort((a, b) => b.avgOverall - a.avgOverall || b.players - a.players)
      .slice(0, limit);
  }

  // ---- 4. Competition queries -------------------------------------------

  /**
   * League table computed from match results. Standard 3-1-0 points,
   * ranked by points, then goal difference, then goals for.
   * Only single-competition league seasons make sense; pass competition to
   * restrict (defaults to all Brasileirão-sourced matches).
   */
  standings(competition: Competition | string = "brasileirao", season?: number): StandingRow[] {
    const c = String(competition).toLowerCase();
    const rows = new Map<string, StandingRow>();
    const ensure = (team: string): StandingRow => {
      const key = normalizeTeamName(team);
      let r = rows.get(key);
      if (!r) {
        r = { rank: 0, team: key, played: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, goalDiff: 0, points: 0 };
        rows.set(key, r);
      }
      return r;
    };

    for (const m of this.store.matches) {
      const inComp = m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c));
      if (!inComp) continue;
      if (season !== undefined && m.season !== season) continue;
      const hk = ensure(m.homeTeam);
      const ak = ensure(m.awayTeam);
      const hg = m.homeGoals ?? 0, ag = m.awayGoals ?? 0;
      hk.played++; ak.played++;
      hk.goalsFor += hg; hk.goalsAgainst += ag;
      ak.goalsFor += ag; ak.goalsAgainst += hg;
      if (hg > ag) { hk.wins++; hk.points += 3; ak.losses++; }
      else if (ag > hg) { ak.wins++; ak.points += 3; hk.losses++; }
      else { hk.draws++; ak.draws++; hk.points++; ak.points++; }
    }

    const list = [...rows.values()];
    for (const r of list) r.goalDiff = r.goalsFor - r.goalsAgainst;
    list.sort((a, b) => b.points - a.points || b.goalDiff - a.goalDiff || b.goalsFor - a.goalsFor || a.team.localeCompare(b.team));
    list.forEach((r, i) => (r.rank = i + 1));
    return list;
  }

  listSeasons(competition?: Competition | string): number[] {
    const seasons = new Set<number>();
    for (const m of this.store.matches) {
      if (competition) {
        const c = String(competition).toLowerCase();
        const inComp = m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c));
        if (!inComp) continue;
      }
      if (m.season !== null) seasons.add(m.season);
    }
    return [...seasons].sort((a, b) => a - b);
  }

  // ---- 5. Statistical analysis ------------------------------------------

  leagueAverages(competition?: Competition | string, season?: number): {
    matches: number;
    totalGoals: number;
    avgGoalsPerMatch: number;
    homeWins: number;
    awayWins: number;
    draws: number;
    homeWinRate: number;
    avgGoalsHome: number;
    avgGoalsAway: number;
  } {
    const c = competition ? String(competition).toLowerCase() : null;
    let matches = 0, totalGoals = 0, homeWins = 0, awayWins = 0, draws = 0, homeGoals = 0, awayGoals = 0;
    for (const m of this.store.matches) {
      if (c) {
        const inComp = m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c));
        if (!inComp) continue;
      }
      if (season !== undefined && m.season !== season) continue;
      const hg = m.homeGoals ?? 0, ag = m.awayGoals ?? 0;
      matches++;
      totalGoals += hg + ag;
      homeGoals += hg;
      awayGoals += ag;
      if (hg > ag) homeWins++;
      else if (ag > hg) awayWins++;
      else draws++;
    }
    const round2 = (n: number) => Math.round(n * 100) / 100;
    return {
      matches,
      totalGoals,
      avgGoalsPerMatch: matches ? round2(totalGoals / matches) : 0,
      homeWins,
      awayWins,
      draws,
      homeWinRate: matches ? round2((homeWins / matches) * 100) : 0,
      avgGoalsHome: matches ? round2(homeGoals / matches) : 0,
      avgGoalsAway: matches ? round2(awayGoals / matches) : 0,
    };
  }

  biggestWins(competition?: Competition | string, season?: number, limit = 10): Match[] {
    const c = competition ? String(competition).toLowerCase() : null;
    const wins: Array<{ m: Match; margin: number }> = [];
    for (const m of this.store.matches) {
      if (c) {
        const inComp = m.competition === c || (m.competition === "extended" && (m.competitionLabel ?? "").toLowerCase().includes(c));
        if (!inComp) continue;
      }
      if (season !== undefined && m.season !== season) continue;
      const margin = Math.abs((m.homeGoals ?? 0) - (m.awayGoals ?? 0));
      if (margin > 0) wins.push({ m, margin });
    }
    wins.sort((a, b) => {
      if (b.margin !== a.margin) return b.margin - a.margin;
      const da = a.m.date ?? "", db = b.m.date ?? "";
      return da < db ? 1 : da > db ? -1 : 0;
    });
    return wins.slice(0, limit).map((w) => w.m);
  }

  bestHomeRecord(limit = 10): StandingRow[] {
    const rows = new Map<string, StandingRow>();
    for (const m of this.store.matches) {
      const key = normalizeTeamName(m.homeTeam);
      if (!key) continue;
      let r = rows.get(key);
      if (!r) {
        r = { rank: 0, team: key, played: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, goalDiff: 0, points: 0 };
        rows.set(key, r);
      }
      const hg = m.homeGoals ?? 0, ag = m.awayGoals ?? 0;
      r.played++;
      r.goalsFor += hg; r.goalsAgainst += ag;
      if (hg > ag) { r.wins++; r.points += 3; }
      else if (hg === ag) { r.draws++; r.points++; }
      else r.losses++;
    }
    const list = [...rows.values()].filter((r) => r.played >= 5);
    for (const r of list) r.goalDiff = r.goalsFor - r.goalsAgainst;
    list.sort((a, b) => b.points / b.played - a.points / a.played || b.points - a.points);
    list.forEach((r, i) => (r.rank = i + 1));
    return list.slice(0, limit);
  }

  /** Cross-file: players whose club matches a team with match data (and vice versa). */
  clubOverview(team: string): { team: string; matchStats: MatchStats; competitions: string[]; topPlayers: Player[] } {
    return {
      team,
      matchStats: this.teamStats(team),
      competitions: this.competitionsForTeam(team),
      topPlayers: this.findPlayers({ club: team, limit: 5 }),
    };
  }
}