import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { parseCsv, parseIntOrNull, parseFloatOrNull } from "./csv.js";
import { canonicalTeam, parseDate, seasonOf, canonicalCompetition } from "./normalize.js";

export interface Match {
  date: string | null; // ISO yyyy-mm-dd
  homeTeam: string; homeKey: string;
  awayTeam: string; awayKey: string;
  homeGoal: number | null; awayGoal: number | null;
  competition: string;
  season: number | null;
  round: number | string | null;
  stage: string | null;
  source: string;
  // BR-Football-Dataset extras (null elsewhere)
  homeCorner: number | null; awayCorner: number | null;
  homeAttack: number | null; awayAttack: number | null;
  homeShots: number | null; awayShots: number | null;
  stadium: string | null;
}
export interface Player {
  id: string; name: string; age: number | null; nationality: string | null;
  overall: number | null; potential: number | null; club: string | null;
  position: string | null; jerseyNumber: number | null; height: string | null; weight: string | null;
  preferredFoot: string | null;
}

function m(partial: Partial<Match> & { homeTeam: string; awayTeam: string }): Match {
  const homeTeam = canonicalTeam(partial.homeTeam), awayTeam = canonicalTeam(partial.awayTeam);
  return {
    date: partial.date ?? null, homeTeam, homeKey: "", awayTeam, awayKey: "",
    homeGoal: partial.homeGoal ?? null, awayGoal: partial.awayGoal ?? null,
    competition: partial.competition ?? "", season: partial.season ?? null,
    round: partial.round ?? null, stage: partial.stage ?? null, source: partial.source ?? "",
    homeCorner: partial.homeCorner ?? null, awayCorner: partial.awayCorner ?? null,
    homeAttack: partial.homeAttack ?? null, awayAttack: partial.awayAttack ?? null,
    homeShots: partial.homeShots ?? null, awayShots: partial.awayShots ?? null,
    stadium: partial.stadium ?? null,
  };
}
// fill keys post-construction (needs normalizeText)
import { normalizeText } from "./normalize.js";
function keyed(match: Match): Match { match.homeKey = normalizeText(match.homeTeam); match.awayKey = normalizeText(match.awayTeam); return match; }

function read(dataDir: string, file: string): Record<string, string>[] | null {
  const p = join(dataDir, file);
  if (!existsSync(p)) return null;
  return parseCsv(readFileSync(p, "utf-8"));
}

export function loadMatches(dataDir: string): Match[] {
  const out: Match[] = [];
  const push = (arr: Record<string, string>[] | null, conv: (r: Record<string, string>) => Match | null) => {
    if (arr) for (const r of arr) { const x = conv(r); if (x) out.push(keyed(x)); }
  };
  push(read(dataDir, "Brasileirao_Matches.csv"), r => {
    const date = parseDate(r["datetime"]);
    if (!r.home_team || !r.away_team) return null;
    return m({ date, homeTeam: r.home_team, awayTeam: r.away_team,
      homeGoal: parseIntOrNull(r.home_goal), awayGoal: parseIntOrNull(r.away_goal),
      competition: "Brasileirão", season: seasonOf(date, r.season), round: parseIntOrNull(r.round), source: "Brasileirao_Matches.csv" });
  });
  push(read(dataDir, "Brazilian_Cup_Matches.csv"), r => {
    const date = parseDate(r.datetime);
    if (!r.home_team || !r.away_team) return null;
    return m({ date, homeTeam: r.home_team, awayTeam: r.away_team,
      homeGoal: parseIntOrNull(r.home_goal), awayGoal: parseIntOrNull(r.away_goal),
      competition: "Copa do Brasil", season: seasonOf(date, r.season),
      round: parseIntOrNull(r.round) ?? r.round ?? null, source: "Brazilian_Cup_Matches.csv" });
  });
  push(read(dataDir, "Libertadores_Matches.csv"), r => {
    const date = parseDate(r.datetime);
    if (!r.home_team || !r.away_team) return null;
    return m({ date, homeTeam: r.home_team, awayTeam: r.away_team,
      homeGoal: parseIntOrNull(r.home_goal), awayGoal: parseIntOrNull(r.away_goal),
      competition: "Copa Libertadores", season: seasonOf(date, r.season),
      stage: r.stage || null, source: "Libertadores_Matches.csv" });
  });
  push(read(dataDir, "BR-Football-Dataset.csv"), r => {
    if (!r.home || !r.away) return null;
    const date = parseDate(r.date);
    return m({ date, homeTeam: r.home, awayTeam: r.away,
      homeGoal: parseFloatOrNull(r.home_goal) == null ? null : Math.round(parseFloatOrNull(r.home_goal)!),
      awayGoal: parseFloatOrNull(r.away_goal) == null ? null : Math.round(parseFloatOrNull(r.away_goal)!),
      competition: canonicalCompetition(r.tournament || ""), season: seasonOf(date),
      homeCorner: parseFloatOrNull(r.home_corner), awayCorner: parseFloatOrNull(r.away_corner),
      homeAttack: parseFloatOrNull(r.home_attack), awayAttack: parseFloatOrNull(r.away_attack),
      homeShots: parseFloatOrNull(r.home_shots), awayShots: parseFloatOrNull(r.away_shots),
      source: "BR-Football-Dataset.csv" });
  });
  push(read(dataDir, "novo_campeonato_brasileiro.csv"), r => {
    const date = parseDate(r.Data);
    if (!r.Equipe_mandante || !r.Equipe_visitante) return null;
    return m({ date, homeTeam: r.Equipe_mandante, awayTeam: r.Equipe_visitante,
      homeGoal: parseIntOrNull(r.Gols_mandante), awayGoal: parseIntOrNull(r.Gols_visitante),
      competition: "Brasileirão", season: seasonOf(date, r.Ano), round: parseIntOrNull(r.Rodada),
      stadium: r.Arena || null, source: "novo_campeonato_brasileiro.csv" });
  });
  // Same fixture appears in multiple source files with dates sometimes
  // offset by a day (e.g. 2019 Brasileirão in Brasileirao_Matches,
  // BR-Football-Dataset and novo_campeonato_brasileiro). Dedupe on
  // unordered teams + score when dates are within 7 days, keeping first-loaded.
  const byFixture = new Map<string, Match[]>();
  const chronological = [...out].sort((a, b) => (a.date ?? "").localeCompare(b.date ?? ""));
  for (const m of chronological) {
    const [a, b] = [m.homeKey, m.awayKey].sort();
    const k = `${a}|${b}|${m.homeGoal}|${m.awayGoal}`;
    const group = byFixture.get(k) ?? byFixture.set(k, []).get(k)!;
    const lastKept = group[group.length - 1];
    if (lastKept?.date && m.date && Math.abs(Date.parse(m.date) - Date.parse(lastKept.date)) <= 7 * 864e5) continue;
    group.push(m);
  }
  const deduped = [...byFixture.values()].flat();
  deduped.sort((a, b) => (a.date ?? "").localeCompare(b.date ?? ""));
  return deduped;
}

export function loadPlayers(dataDir: string): Player[] {
  const rows = read(dataDir, "fifa_data.csv") ?? [];
  return rows.filter(r => r.Name).map(r => ({
    id: r.ID ?? "", name: r.Name, age: parseIntOrNull(r.Age),
    nationality: r.Nationality || null, overall: parseIntOrNull(r.Overall),
    potential: parseIntOrNull(r.Potential), club: r.Club || null,
    position: r.Position || null, jerseyNumber: parseIntOrNull(r["Jersey Number"]),
    height: r.Height || null, weight: r.Weight || null, preferredFoot: r["Preferred Foot"] || null,
  }));
}

export interface LoadedData { matches: Match[]; players: Player[]; sources: string[]; }
export function loadAll(dataDir: string): LoadedData {
  const matches = loadMatches(dataDir);
  const players = loadPlayers(dataDir);
  const sources = ["Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
    "BR-Football-Dataset.csv", "novo_campeonato_brasileiro.csv", "fifa_data.csv"]
    .filter(f => existsSync(join(dataDir, f)));
  return { matches, players, sources };
}
