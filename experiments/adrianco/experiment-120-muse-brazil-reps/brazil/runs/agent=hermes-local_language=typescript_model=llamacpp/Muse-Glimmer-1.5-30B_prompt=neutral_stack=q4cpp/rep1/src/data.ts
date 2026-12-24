import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { parseCsv, normalizeTeamName, parseDate, parseIntOrNull, parseNumOrNull, stripAccents, teamMatches, round2, pct } from "./normalize";
import type { Match, Player, MatchQuery, TeamStats, StandingRow, SourceId } from "./types";

const CANON: Record<string, string> = {
  "brasileirao": "Brasileirão", "serie a": "Brasileirão", "serie b": "Serie B", "serie c": "Serie C",
  "copa do brasil": "Copa do Brasil", "libertadores": "Copa Libertadores",
};
export function canonicalCompetition(raw: string): string {
  return CANON[stripAccents(raw.toLowerCase().trim())] ?? raw;
}

const SKILL_COLS = ["Crossing","Finishing","HeadingAccuracy","ShortPassing","Dribbling","SprintSpeed","Agility","Reactions","BallControl","ShotPower","Stamina","Strength","GKDiving","GKReflexes"];

function base(source: SourceId, competition: string, date: string | null, season: number | null,
  round: number | null, stage: string | null, home: string, away: string,
  hg: number | null, ag: number | null, stadium: string | null = null): Match {
  return { source, competition, competitionCanonical: canonicalCompetition(competition), date, season,
    round, stage, homeTeam: home.trim(), awayTeam: away.trim(),
    homeKey: normalizeTeamName(home), awayKey: normalizeTeamName(away),
    homeGoals: hg, awayGoals: ag, stadium,
    homeCorners: null, awayCorners: null, homeAttacks: null, awayAttacks: null,
    homeShots: null, awayShots: null, halfTimeResult: null, fullTimeResult: null };
}

function loadRows(dataDir: string, file: string): Record<string, string>[] {
  const p = join(dataDir, file);
  if (!existsSync(p)) throw new Error(`Data file not found: ${p}`);
  return parseCsv(readFileSync(p, "utf-8"));
}

function loadBrasileirao(dataDir: string): Match[] {
  return loadRows(dataDir, "Brasileirao_Matches.csv").filter(r => r.home_team && r.away_team).map(r =>
    base("brasileirao", "Brasileirão", parseDate(r.datetime), parseIntOrNull(r.season), parseIntOrNull(r.round), null,
      r.home_team, r.away_team, parseIntOrNull(r.home_goal), parseIntOrNull(r.away_goal)));
}
function loadCopa(dataDir: string): Match[] {
  return loadRows(dataDir, "Brazilian_Cup_Matches.csv").filter(r => r.home_team && r.away_team).map(r =>
    base("copa-do-brasil", "Copa do Brasil", parseDate(r.datetime), parseIntOrNull(r.season), parseIntOrNull(r.round), null,
      r.home_team, r.away_team, parseIntOrNull(r.home_goal), parseIntOrNull(r.away_goal)));
}
function loadLibertadores(dataDir: string): Match[] {
  return loadRows(dataDir, "Libertadores_Matches.csv").filter(r => r.home_team && r.away_team).map(r =>
    base("libertadores", "Copa Libertadores", parseDate(r.datetime), parseIntOrNull(r.season), null, r.stage || null,
      r.home_team, r.away_team, parseIntOrNull(r.home_goal), parseIntOrNull(r.away_goal)));
}
function loadBrFootball(dataDir: string): Match[] {
  return loadRows(dataDir, "BR-Football-Dataset.csv").filter(r => r.home && r.away).map(r => {
    const date = parseDate(r.date);
    const m = base("br-football", r.tournament || "Unknown", date, date ? parseInt(date.slice(0, 4), 10) : null,
      null, null, r.home, r.away, parseIntOrNull(r.home_goal), parseIntOrNull(r.away_goal));
    m.homeCorners = parseIntOrNull(r.home_corner); m.awayCorners = parseIntOrNull(r.away_corner);
    m.homeAttacks = parseIntOrNull(r.home_attack); m.awayAttacks = parseIntOrNull(r.away_attack);
    m.homeShots = parseIntOrNull(r.home_shots); m.awayShots = parseIntOrNull(r.away_shots);
    m.halfTimeResult = r.ht_result || null; m.fullTimeResult = r.at_result || null;
    return m;
  });
}
function loadHistorico(dataDir: string): Match[] {
  return loadRows(dataDir, "novo_campeonato_brasileiro.csv").filter(r => r.Equipe_mandante && r.Equipe_visitante).map(r =>
    base("historico", "Brasileirão", parseDate(r.Data), parseIntOrNull(r.Ano), parseIntOrNull(r.Rodada), null,
      r.Equipe_mandante, r.Equipe_visitante, parseIntOrNull(r.Gols_mandante), parseIntOrNull(r.Gols_visitante),
      r.Arena || null));
}
function loadPlayers(dataDir: string): Player[] {
  return loadRows(dataDir, "fifa_data.csv").filter(r => r.Name).map(r => {
    const skills: Record<string, number | null> = {};
    for (const c of SKILL_COLS) skills[c] = parseNumOrNull(r[c]);
    return { id: r.ID ?? "", name: r.Name, age: parseIntOrNull(r.Age), nationality: r.Nationality ?? "",
      overall: parseIntOrNull(r.Overall), potential: parseIntOrNull(r.Potential), club: r.Club ?? "",
      position: r.Position ?? "", jerseyNumber: parseIntOrNull(r["Jersey Number"]),
      height: r.Height ?? "", weight: r.Weight ?? "", skills };
  });
}

export const DERBIES: [string, string][] = [
  ["flamengo", "fluminense"], ["palmeiras", "santos"], ["palmeiras", "sao paulo"],
  ["corinthians", "sao paulo"], ["corinthians", "palmeiras"], ["gremio", "internacional"],
  ["atletico", "cruzeiro"], ["bahia", "vitoria"], ["fluminense", "botafogo"],
  ["flamengo", "botafogo"], ["flamengo", "vasco da gama"], ["santos", "sao paulo"],
];

export class SoccerData {
  matches: Match[]; players: Player[];
  readonly dataDir: string;
  constructor(dataDir: string) {
    this.dataDir = dataDir;
    this.matches = [
      ...loadBrasileirao(dataDir), ...loadCopa(dataDir), ...loadLibertadores(dataDir),
      ...loadBrFootball(dataDir), ...loadHistorico(dataDir),
    ].sort((a, b) => (a.date ?? "").localeCompare(b.date ?? ""));
    this.players = loadPlayers(dataDir);
  }
  static load(dataDir?: string): SoccerData { return new SoccerData(dataDir ?? join(process.cwd(), "data", "kaggle")); }

  counts(): Record<string, number> {
    const c: Record<string, number> = {};
    for (const m of this.matches) c[m.source] = (c[m.source] ?? 0) + 1;
    c.players = this.players.length; c.matches = this.matches.length;
    return c;
  }

  searchMatches(q: MatchQuery): Match[] {
    const compKey = q.competition ? normalizeTeamName(q.competition) : null;
    const keyOf = (t?: string) => (t ? normalizeTeamName(t) : null);
    const kTeam = keyOf(q.team), kTeam2 = keyOf(q.team2), kHome = keyOf(q.homeTeam), kAway = keyOf(q.awayTeam);
    const matchKey = (key: string | null, teamKey: string) => !key || key === teamKey || teamKey.includes(key) || key.includes(teamKey);
    let out = this.matches.filter(m => {
      if (kTeam && !matchKey(kTeam, m.homeKey) && !matchKey(kTeam, m.awayKey)) return false;
      if (kTeam2 && kTeam && !((matchKey(kTeam, m.homeKey) && matchKey(kTeam2, m.awayKey)) ||
                       (matchKey(kTeam, m.awayKey) && matchKey(kTeam2, m.homeKey)))) return false;
      if (kHome && !matchKey(kHome, m.homeKey)) return false;
      if (kAway && !matchKey(kAway, m.awayKey)) return false;
      if (compKey && normalizeTeamName(m.competitionCanonical) !== compKey && normalizeTeamName(m.competition) !== compKey) return false;
      if (q.season !== undefined && m.season !== q.season) return false;
      if (q.from && (!m.date || m.date < q.from)) return false;
      if (q.to && (!m.date || m.date > q.to)) return false;
      if (q.round !== undefined && m.round !== q.round) return false;
      if (q.stage && (m.stage ?? "").toLowerCase() !== q.stage.toLowerCase()) return false;
      return true;
    });
    const offset = q.offset ?? 0, limit = q.limit ?? 50;
    return out.slice(offset, offset + limit);
  }

  /** All matches (no limit) for a query, for aggregations. */
  private allMatches(q: Omit<MatchQuery, "limit" | "offset">): Match[] { return this.searchMatches({ ...q, limit: 1_000_000 }); }

  lastMatch(teamA: string, teamB?: string): Match | null {
    const list = this.allMatches(teamB ? { team: teamA, team2: teamB } : { team: teamA });
    return list.length ? list[list.length - 1] : null;
  }

  headToHead(teamA: string, teamB: string): { matches: Match[]; winsA: number; winsB: number; draws: number; goalsA: number; goalsB: number } {
    const matches = this.allMatches({ team: teamA, team2: teamB });
    const ka = normalizeTeamName(teamA), kb = normalizeTeamName(teamB);
    let winsA = 0, winsB = 0, draws = 0, goalsA = 0, goalsB = 0;
    for (const m of matches) {
      if (m.homeGoals == null || m.awayGoals == null) continue;
      const aHome = m.homeKey === ka;
      const gA = aHome ? m.homeGoals : m.awayGoals, gB = aHome ? m.awayGoals : m.homeGoals;
      goalsA += gA; goalsB += gB;
      if (gA > gB) winsA++; else if (gB > gA) winsB++; else draws++;
    }
    return { matches, winsA, winsB, draws, goalsA, goalsB };
  }

  teamStats(team: string, opts: { competition?: string; season?: number; homeOnly?: boolean; awayOnly?: boolean } = {}): TeamStats {
    const key = normalizeTeamName(team);
    let display = team; const rows = this.allMatches({ team, ...opts });
    const agg: TeamStats = { team, matches: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, winRate: 0, goalDifference: 0 };
    for (const m of rows) {
      const isHome = m.homeKey === key;
      if (opts.homeOnly && !isHome) continue;
      if (opts.awayOnly && isHome) continue;
      if (m.homeGoals == null || m.awayGoals == null) continue;
      display = isHome ? m.homeTeam : m.awayTeam;
      const gf = isHome ? m.homeGoals : m.awayGoals, ga = isHome ? m.awayGoals : m.homeGoals;
      agg.matches++; agg.goalsFor += gf; agg.goalsAgainst += ga;
      if (gf > ga) agg.wins++; else if (gf < ga) agg.losses++; else agg.draws++;
    }
    agg.team = display; agg.winRate = pct(agg.wins, agg.matches);
    agg.goalDifference = agg.goalsFor - agg.goalsAgainst;
    return agg;
  }

  /** Standings for one competition+season. Uses ONE source per season to avoid double-counting
   *  overlapping files: historico (<=2019) for Brasileirão, brasileirao (>2019), else the file(s)
   *  whose canonical competition matches. BR-Football's season is derived from its date. */
  standings(competition: string, season: number): StandingRow[] {
    const canon = canonicalCompetition(competition);
    let pool: Match[];
    if (canon === "Brasileirão" && season <= 2019) pool = this.matches.filter(m => m.source === "historico" && m.season === season);
    else if (canon === "Brasileirão") pool = this.matches.filter(m => m.source === "brasileirao" && m.season === season);
    else pool = this.matches.filter(m => m.competitionCanonical === canon && m.season === season && m.source !== "historico");
    const byKey = new Map<string, TeamStats & { display: string }>();
    const get = (key: string, display: string) => {
      if (!byKey.has(key)) byKey.set(key, { team: display, matches: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, winRate: 0, goalDifference: 0, display });
      return byKey.get(key)!;
    };
    for (const m of pool) {
      if (m.homeGoals == null || m.awayGoals == null) continue;
      const h = get(m.homeKey, m.homeTeam), a = get(m.awayKey, m.awayTeam);
      h.matches++; a.matches++; h.goalsFor += m.homeGoals; h.goalsAgainst += m.awayGoals;
      a.goalsFor += m.awayGoals; a.goalsAgainst += m.homeGoals;
      if (m.homeGoals > m.awayGoals) { h.wins++; a.losses++; }
      else if (m.homeGoals < m.awayGoals) { a.wins++; h.losses++; }
      else { h.draws++; a.draws++; }
    }
    const rows: StandingRow[] = [...byKey.values()].map(r => ({
      team: r.display, matches: r.matches, wins: r.wins, draws: r.draws, losses: r.losses,
      goalsFor: r.goalsFor, goalsAgainst: r.goalsAgainst,
      points: r.wins * 3 + r.draws, winRate: pct(r.wins, r.matches), goalDifference: r.goalsFor - r.goalsAgainst,
      position: 0,
    })).sort((a, b) => b.points - a.points || b.goalDifference - a.goalDifference || b.goalsFor - a.goalsFor || a.team.localeCompare(b.team));
    rows.forEach((r, i) => { r.position = i + 1; });
    return rows;
  }

  biggestWins(opts: { competition?: string; season?: number; limit?: number } = {}): Match[] {
    return this.allMatches(opts)
      .filter(m => m.homeGoals != null && m.awayGoals != null)
      .sort((a, b) => Math.abs(b.homeGoals! - b.awayGoals!) - Math.abs(a.homeGoals! - a.awayGoals!) || (a.date ?? "").localeCompare(b.date ?? ""))
      .slice(0, opts.limit ?? 10);
  }

  competitionStats(competition?: string, season?: number) {
    const rows = this.allMatches({ competition, season }).filter(m => m.homeGoals != null && m.awayGoals != null);
    const totalGoals = rows.reduce((s, m) => s + m.homeGoals! + m.awayGoals!, 0);
    const homeWins = rows.filter(m => m.homeGoals! > m.awayGoals!).length;
    const awayWins = rows.filter(m => m.awayGoals! > m.homeGoals!).length;
    const draws = rows.length - homeWins - awayWins;
    return { matches: rows.length, totalGoals, averageGoalsPerMatch: rows.length ? round2(totalGoals / rows.length) : 0,
      homeWins, awayWins, draws, homeWinRate: pct(homeWins, rows.length), awayWinRate: pct(awayWins, rows.length), drawRate: pct(draws, rows.length) };
  }

  /** Best home/away record among teams with at least minMatches (default 10). */
  bestRecord(side: "home" | "away", minMatches = 10): TeamStats[] {
    const teams = new Map<string, string>();
    for (const m of this.matches) { teams.set(m.homeKey, m.homeTeam); teams.set(m.awayKey, m.awayTeam); }
    return [...teams.entries()]
      .map(([key, name]) => this.teamStats(name, side === "home" ? { homeOnly: true } : { awayOnly: true }))
      .filter(s => s.matches >= minMatches)
      .sort((a, b) => b.winRate - a.winRate || b.goalsFor - a.goalsFor || b.matches - a.matches)
      .slice(0, 10);
  }

  mostGoals(competition: string, season?: number): TeamStats[] {
    const teams = new Map<string, string>();
    for (const m of this.allMatches({ competition, season })) { teams.set(m.homeKey, m.homeTeam); teams.set(m.awayKey, m.awayTeam); }
    return [...teams.values()].map(t => this.teamStats(t, { competition, season }))
      .filter(s => s.matches > 0).sort((a, b) => b.goalsFor - a.goalsFor).slice(0, 10);
  }

  competitionsForTeam(team: string): { competition: string; matches: number }[] {
    const counts = new Map<string, number>();
    for (const m of this.allMatches({ team })) counts.set(m.competitionCanonical, (counts.get(m.competitionCanonical) ?? 0) + 1);
    return [...counts.entries()].map(([competition, matches]) => ({ competition, matches })).sort((a, b) => b.matches - a.matches);
  }

  derbies(opts: { season?: number; from?: string; to?: string; limit?: number } = {}): Match[] {
    const set = new Set(DERBIES.flatMap(([a, b]) => [`${a}|${b}`, `${b}|${a}`]));
    return this.allMatches(opts).filter(m => set.has(`${m.homeKey}|${m.awayKey}`)).slice(0, opts.limit ?? 50);
  }

  // ---- Players ----
  searchPlayers(opts: { name?: string; nationality?: string; club?: string; position?: string; minOverall?: number; limit?: number } = {}): Player[] {
    const out = this.players.filter(p => {
      if (opts.name) {
        const q = stripAccents(opts.name).toLowerCase(), n = stripAccents(p.name).toLowerCase();
        const ok = n.includes(q)
          || q.split(/\s+/).every((tok, i, toks) => n.includes(tok)
              || toks.length > 1 && i < toks.length - 1
              && n.split(/\s+/).some(w => w.length <= 2 && w[0] === tok[0])); // "Lionel Messi" -> "L. Messi"
        if (!ok) return false;
      }
      if (opts.nationality && stripAccents(p.nationality).toLowerCase() !== stripAccents(opts.nationality).toLowerCase()) return false;
      if (opts.club && !teamMatches(opts.club, p.club)) return false;
      if (opts.position && p.position.toUpperCase() !== opts.position.toUpperCase()) return false;
      if (opts.minOverall !== undefined && (p.overall ?? 0) < opts.minOverall) return false;
      return true;
    });
    return out.sort((a, b) => (b.overall ?? 0) - (a.overall ?? 0) || a.name.localeCompare(b.name)).slice(0, opts.limit ?? 20);
  }

  /** Forward positions (attacking third). */
  forwards(club?: string): Player[] {
    const fwd = new Set(["ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS", "LAM", "RAM"]);
    return this.searchPlayers({ club, limit: 1_000_000 }).filter(p => fwd.has(p.position));
  }

  playersByClub(club: string, limit = 20): Player[] { return this.searchPlayers({ club, limit }); }

  topBrazilian(limit = 10): Player[] { return this.searchPlayers({ nationality: "Brazil", limit }); }

  brazilianAtBrazilianClubs(): { club: string; players: number; avgOverall: number }[] {
    const clubs = new Set(["flamengo", "palmeiras", "santos", "corinthians", "sao paulo", "gremio", "internacional", "fluminense", "botafogo", "vasco da gama", "cruzeiro", "atletico mineiro", "athletico", "bahia", "vitoria", "sport club do recife", "chapecoense", "ceara sporting club", "america fc minas gerais", "parana", "goias", "ponte preta", "avai", "figueirense", "atletico", "atletico goianiense", "sport", "fortaleza", "nautico", "juventude", "bragantino", "criciuma", "paysandu", "america"]);
    const byClub = new Map<string, { club: string; players: number; sum: number }>();
    for (const p of this.players) {
      if (p.nationality !== "Brazil" || p.overall == null) continue;
      const key = normalizeTeamName(p.club);
      if (!clubs.has(key)) continue;
      const e = byClub.get(key) ?? { club: p.club, players: 0, sum: 0 };
      e.players++; e.sum += p.overall; byClub.set(key, e);
    }
    return [...byClub.values()].map(e => ({ club: e.club, players: e.players, avgOverall: round2(e.sum / e.players) })).sort((a, b) => b.players - a.players);
  }
}
