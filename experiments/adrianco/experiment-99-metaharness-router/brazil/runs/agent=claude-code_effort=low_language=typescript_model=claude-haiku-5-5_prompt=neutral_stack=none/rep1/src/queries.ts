/**
 * Pure query functions over the loaded datasets. No I/O here, so every
 * behaviour is unit-testable against small in-memory fixtures.
 */
import { normalizeText, normalizeTeam } from "./normalize.js";
import { COMPETITIONS } from "./loader.js";
import type { Match, Player } from "./types.js";

export interface MatchFilter {
  team?: string;
  opponent?: string;
  competition?: string;
  season?: number;
  dateFrom?: string;
  dateTo?: string;
}

export function filterMatches(matches: Match[], f: MatchFilter): Match[] {
  const team = f.team ? normalizeTeam(f.team) : undefined;
  const opponent = f.opponent ? normalizeTeam(f.opponent) : undefined;
  const comp = f.competition ? normalizeText(f.competition) : undefined;

  return matches.filter((m) => {
    if (f.season !== undefined && m.season !== f.season) return false;
    if (f.dateFrom && m.date < f.dateFrom) return false;
    if (f.dateTo && m.date > f.dateTo) return false;
    if (comp && !normalizeText(m.competition).includes(comp)) return false;
    if (team && !(keyMatches(m.homeKey, team) || keyMatches(m.awayKey, team))) return false;
    if (opponent) {
      const sides = [m.homeKey, m.awayKey];
      if (!sides.some((k) => keyMatches(k, opponent))) return false;
    }
    return true;
  });
}

/** Team query matches a key exactly or as a substring ("flamengo" in "flamengo"). */
function keyMatches(key: string, query: string): boolean {
  return key === query || (query.length >= 3 && key.includes(query));
}

export function findMatches(
  matches: Match[],
  f: MatchFilter & { limit?: number } = {},
): { total: number; matches: Match[] } {
  const found = filterMatches(matches, f).sort((a, b) => b.date.localeCompare(a.date));
  return { total: found.length, matches: found.slice(0, f.limit ?? 50) };
}

/** Resolves a free-text team name to one canonical key present in the data, or null. */
export function resolveTeam(matches: Match[], query: string): string | null {
  const q = normalizeTeam(query);
  const counts = new Map<string, number>();
  for (const m of matches) {
    for (const k of [m.homeKey, m.awayKey]) {
      if (keyMatches(k, q)) counts.set(k, (counts.get(k) ?? 0) + 1);
    }
  }
  if (counts.has(q)) return q;
  let best: string | null = null;
  let bestCount = -1;
  for (const [k, c] of counts) {
    if (c > bestCount || (c === bestCount && best !== null && k < best)) {
      best = k;
      bestCount = c;
    }
  }
  return best;
}

export interface TeamRecord {
  team: string;
  played: number;
  wins: number;
  draws: number;
  losses: number;
  goalsFor: number;
  goalsAgainst: number;
  winRate: number;
}

export type Venue = "home" | "away" | "any";

export function teamRecord(
  matches: Match[],
  teamQuery: string,
  f: Omit<MatchFilter, "team" | "opponent"> & { venue?: Venue } = {},
): TeamRecord | null {
  const key = resolveTeam(matches, teamQuery);
  if (!key) return null;
  const venue = f.venue ?? "any";
  const rec: TeamRecord = {
    team: displayFor(matches, key),
    played: 0, wins: 0, draws: 0, losses: 0,
    goalsFor: 0, goalsAgainst: 0, winRate: 0,
  };
  for (const m of filterMatches(matches, { ...f, team: key })) {
    const isHome = m.homeKey === key;
    if (venue === "home" && !isHome) continue;
    if (venue === "away" && isHome) continue;
    const gf = isHome ? m.homeGoals : m.awayGoals;
    const ga = isHome ? m.awayGoals : m.homeGoals;
    rec.played++;
    rec.goalsFor += gf;
    rec.goalsAgainst += ga;
    if (gf > ga) rec.wins++;
    else if (gf === ga) rec.draws++;
    else rec.losses++;
  }
  rec.winRate = rec.played === 0 ? 0 : round1((rec.wins / rec.played) * 100);
  return rec;
}

export interface HeadToHead {
  teamA: string;
  teamB: string;
  played: number;
  winsA: number;
  winsB: number;
  draws: number;
  matches: Match[];
}

export function headToHead(matches: Match[], a: string, b: string): HeadToHead | null {
  const ka = resolveTeam(matches, a);
  const kb = resolveTeam(matches, b);
  if (!ka || !kb || ka === kb) return null;
  const found = matches
    .filter((m) => (m.homeKey === ka && m.awayKey === kb) || (m.homeKey === kb && m.awayKey === ka))
    .sort((x, y) => y.date.localeCompare(x.date));
  const h2h: HeadToHead = {
    teamA: displayFor(matches, ka), teamB: displayFor(matches, kb),
    played: found.length, winsA: 0, winsB: 0, draws: 0, matches: found,
  };
  for (const m of found) {
    const aGoals = m.homeKey === ka ? m.homeGoals : m.awayGoals;
    const bGoals = m.homeKey === ka ? m.awayGoals : m.homeGoals;
    if (aGoals > bGoals) h2h.winsA++;
    else if (bGoals > aGoals) h2h.winsB++;
    else h2h.draws++;
  }
  return h2h;
}

export interface StandingRow {
  position: number;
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

/** League table from match results: 3 pts win, 1 draw, 0 loss. */
export function standings(
  matches: Match[],
  f: { competition?: string; season: number },
): StandingRow[] {
  const table = new Map<string, StandingRow>();
  const row = (key: string, display: string): StandingRow => {
    let r = table.get(key);
    if (!r) {
      r = { position: 0, team: display, played: 0, wins: 0, draws: 0, losses: 0,
            goalsFor: 0, goalsAgainst: 0, goalDiff: 0, points: 0 };
      table.set(key, r);
    }
    return r;
  };
  const games = filterMatches(matches, {
    competition: f.competition ?? COMPETITIONS.brasileirao,
    season: f.season,
  });
  for (const m of games) {
    const h = row(m.homeKey, m.home);
    const a = row(m.awayKey, m.away);
    for (const [r, gf, ga] of [[h, m.homeGoals, m.awayGoals], [a, m.awayGoals, m.homeGoals]] as const) {
      r.played++;
      r.goalsFor += gf;
      r.goalsAgainst += ga;
      if (gf > ga) { r.wins++; r.points += 3; }
      else if (gf === ga) { r.draws++; r.points += 1; }
      else r.losses++;
    }
  }
  const rows = [...table.values()];
  for (const r of rows) r.goalDiff = r.goalsFor - r.goalsAgainst;
  rows.sort((x, y) =>
    y.points - x.points || y.wins - x.wins || y.goalDiff - x.goalDiff ||
    y.goalsFor - x.goalsFor || x.team.localeCompare(y.team));
  rows.forEach((r, i) => (r.position = i + 1));
  return rows;
}

export interface MatchStats {
  matches: number;
  averageGoalsPerMatch: number;
  homeWinRate: number;
  drawRate: number;
  awayWinRate: number;
  biggestWins: Match[];
}

export function matchStats(
  matches: Match[],
  f: MatchFilter & { topN?: number } = {},
): MatchStats {
  const games = filterMatches(matches, f);
  let goals = 0, homeWins = 0, draws = 0, awayWins = 0;
  for (const m of games) {
    goals += m.homeGoals + m.awayGoals;
    if (m.homeGoals > m.awayGoals) homeWins++;
    else if (m.homeGoals === m.awayGoals) draws++;
    else awayWins++;
  }
  const n = games.length;
  const biggestWins = games
    .filter((m) => m.homeGoals !== m.awayGoals)
    .sort((x, y) => margin(y) - margin(x) || y.date.localeCompare(x.date))
    .slice(0, f.topN ?? 5);
  return {
    matches: n,
    averageGoalsPerMatch: n === 0 ? 0 : round2(goals / n),
    homeWinRate: n === 0 ? 0 : round1((homeWins / n) * 100),
    drawRate: n === 0 ? 0 : round1((draws / n) * 100),
    awayWinRate: n === 0 ? 0 : round1((awayWins / n) * 100),
    biggestWins,
  };
}

const margin = (m: Match) => Math.abs(m.homeGoals - m.awayGoals);

export type PlayerPositionGroup = "forward" | "midfielder" | "defender" | "goalkeeper";

const POSITION_GROUPS: Record<PlayerPositionGroup, string[]> = {
  forward: ["ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"],
  midfielder: ["CM", "CAM", "CDM", "LM", "RM", "LCM", "RCM", "LAM", "RAM", "LDM", "RDM"],
  defender: ["CB", "LB", "RB", "LCB", "RCB", "LWB", "RWB"],
  goalkeeper: ["GK"],
};

export interface PlayerFilter {
  name?: string;
  nationality?: string;
  club?: string;
  position?: string;
  positionGroup?: PlayerPositionGroup;
  minOverall?: number;
  sortBy?: "overall" | "potential" | "age";
  limit?: number;
}

export function searchPlayers(players: Player[], f: PlayerFilter): Player[] {
  const name = f.name ? normalizeText(f.name) : undefined;
  const nat = f.nationality ? normalizeText(f.nationality) : undefined;
  const club = f.club ? normalizeText(f.club) : undefined;
  const pos = f.position?.toUpperCase();
  const group = f.positionGroup ? POSITION_GROUPS[f.positionGroup] : undefined;

  const found = players.filter((p) => {
    if (name && !normalizeText(p.name).includes(name)) return false;
    if (nat && !normalizeText(p.nationality).includes(nat)) return false;
    if (club && !normalizeText(p.club).includes(club)) return false;
    if (pos && p.position !== pos) return false;
    if (group && !group.includes(p.position)) return false;
    if (f.minOverall !== undefined && p.overall < f.minOverall) return false;
    return true;
  });
  const sortBy = f.sortBy ?? "overall";
  found.sort((a, b) => {
    if (sortBy === "age") return a.age - b.age || a.name.localeCompare(b.name);
    return b[sortBy] - a[sortBy] || a.name.localeCompare(b.name);
  });
  return found.slice(0, f.limit ?? 20);
}

/** Players grouped by club, with count and average overall, for clubs matching the filter. */
export function clubSummary(
  players: Player[],
  f: { nationality?: string; minCount?: number },
): { club: string; players: number; averageOverall: number }[] {
  const nat = f.nationality ? normalizeText(f.nationality) : undefined;
  const groups = new Map<string, { count: number; total: number; display: string }>();
  for (const p of players) {
    if (nat && !normalizeText(p.nationality).includes(nat)) continue;
    const key = normalizeTeam(p.club);
    const g = groups.get(key) ?? { count: 0, total: 0, display: p.club };
    g.count++;
    g.total += p.overall;
    groups.set(key, g);
  }
  return [...groups.values()]
    .filter((g) => g.count >= (f.minCount ?? 1))
    .map((g) => ({ club: g.display, players: g.count, averageOverall: round1(g.total / g.count) }))
    .sort((a, b) => b.averageOverall - a.averageOverall || b.players - a.players);
}

function displayFor(matches: Match[], key: string): string {
  for (const m of matches) {
    if (m.homeKey === key) return m.home;
    if (m.awayKey === key) return m.away;
  }
  return key;
}

const round1 = (n: number) => Math.round(n * 10) / 10;
const round2 = (n: number) => Math.round(n * 100) / 100;
