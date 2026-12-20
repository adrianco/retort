/**
 * Loaders for the six provided Kaggle CSVs. Each maps its native schema
 * onto the unified Match / Player types, handling its own date formats,
 * goal encodings ("1.0"), Portuguese column names and round/stage fields.
 * Missing/unreadable files are reported, not fatal: the engine still works
 * with whatever loaded, and `loadDataset` surfaces the error list.
 */
import { readFileSync, existsSync } from "node:fs";
import { basename, join } from "node:path";
import { parseCsv } from "./csv.js";
import {
  normalizeTeam, parseDate, isoDate, normalizeCompetition,
  parseNumber, seasonOf,
} from "./normalize.js";
import type { Match, Player } from "./types.js";

export interface LoadResult {
  matches: Match[];
  players: Player[];
  filesLoaded: string[];
  errors: string[];
}

function num(row: Record<string, string>, ...keys: string[]): number | null {
  for (const k of keys) if (k in row && row[k] !== "") return parseNumber(row[k]);
  return null;
}

function makeMatch(p: {
  dateRaw?: string; home: string; away: string; homeGoals: number | null;
  awayGoals: number | null; competition: string; seasonRaw?: string;
  round?: number | null; stage?: string | null; source: string; index: number;
  extra?: Partial<Match>;
}): Match {
  const date = parseDate(p.dateRaw);
  return {
    id: `${p.source}#${p.index}`,
    date, dateIso: isoDate(date),
    homeTeam: p.home, awayTeam: p.away,
    homeId: normalizeTeam(p.home), awayId: normalizeTeam(p.away),
    homeGoals: p.homeGoals, awayGoals: p.awayGoals,
    competition: p.competition,
    season: seasonOf(date, p.seasonRaw),
    round: p.round ?? null, stage: p.stage ?? null,
    source: p.source, ...p.extra,
  };
}

function loadRows(dir: string, file: string, result: LoadResult): Array<Record<string, string>> {
  const path = join(dir, file);
  if (!existsSync(path)) { result.errors.push(`${file}: not found`); return []; }
  try {
    result.filesLoaded.push(file);
    return parseCsv(readFileSync(path, "utf-8"));
  } catch (e) {
    result.errors.push(`${file}: ${(e as Error).message}`);
    return [];
  }
}

function loadBrasileirao(dir: string, r: LoadResult): Match[] {
  return loadRows(dir, "Brasileirao_Matches.csv", r).map((row, i) => makeMatch({
    dateRaw: row["datetime"], home: row["home_team"], away: row["away_team"],
    homeGoals: num(row, "home_goal"), awayGoals: num(row, "away_goal"),
    competition: "Brasileirão", seasonRaw: row["season"], round: num(row, "round"),
    source: "Brasileirao_Matches.csv", index: i,
  }));
}

function loadBrazilianCup(dir: string, r: LoadResult): Match[] {
  return loadRows(dir, "Brazilian_Cup_Matches.csv", r).map((row, i) => makeMatch({
    dateRaw: row["datetime"], home: row["home_team"], away: row["away_team"],
    homeGoals: num(row, "home_goal"), awayGoals: num(row, "away_goal"),
    competition: "Copa do Brasil", seasonRaw: row["season"], round: num(row, "round"),
    source: "Brazilian_Cup_Matches.csv", index: i,
  }));
}

function loadLibertadores(dir: string, r: LoadResult): Match[] {
  return loadRows(dir, "Libertadores_Matches.csv", r).map((row, i) => makeMatch({
    dateRaw: row["datetime"], home: row["home_team"], away: row["away_team"],
    homeGoals: num(row, "home_goal"), awayGoals: num(row, "away_goal"),
    competition: "Copa Libertadores", seasonRaw: row["season"],
    stage: row["stage"] || null, source: "Libertadores_Matches.csv", index: i,
  }));
}

function loadBrFootball(dir: string, r: LoadResult): Match[] {
  return loadRows(dir, "BR-Football-Dataset.csv", r).map((row, i) => makeMatch({
    dateRaw: row["date"], home: row["home"], away: row["away"],
    homeGoals: num(row, "home_goal"), awayGoals: num(row, "away_goal"),
    competition: normalizeCompetition(row["tournament"]),
    source: "BR-Football-Dataset.csv", index: i,
    extra: {
      homeCorners: num(row, "home_corner"), awayCorners: num(row, "away_corner"),
      homeShots: num(row, "home_shots"), awayShots: num(row, "away_shots"),
    },
  }));
}

function loadNovo(dir: string, r: LoadResult): Match[] {
  return loadRows(dir, "novo_campeonato_brasileiro.csv", r).map((row, i) => makeMatch({
    dateRaw: row["Data"], home: row["Equipe_mandante"], away: row["Equipe_visitante"],
    homeGoals: num(row, "Gols_mandante"), awayGoals: num(row, "Gols_visitante"),
    competition: "Brasileirão", seasonRaw: row["Ano"], round: num(row, "Rodada"),
    source: "novo_campeonato_brasileiro.csv", index: i,
    extra: { stadium: row["Arena"] || null },
  }));
}

function loadPlayers(dir: string, r: LoadResult): Player[] {
  return loadRows(dir, "fifa_data.csv", r).map((row) => {
    const club = row["Club"] || null;
    return {
      id: row["ID"] || "", name: row["Name"] || "",
      age: num(row, "Age"), nationality: row["Nationality"] || null,
      overall: num(row, "Overall"), potential: num(row, "Potential"),
      club, clubId: club ? normalizeTeam(club) : "",
      position: row["Position"] || null, jerseyNumber: num(row, "Jersey Number"),
      height: row["Height"] || null, weight: row["Weight"] || null,
      source: "fifa_data.csv",
    };
  });
}

export function loadDataset(dataDir: string): LoadResult {
  const result: LoadResult = { matches: [], players: [], filesLoaded: [], errors: [] };
  result.matches.push(...loadBrasileirao(dataDir, result));
  result.matches.push(...loadBrazilianCup(dataDir, result));
  result.matches.push(...loadLibertadores(dataDir, result));
  result.matches.push(...loadBrFootball(dataDir, result));
  result.matches.push(...loadNovo(dataDir, result));
  result.players = loadPlayers(dataDir, result);
  // The six files overlap (e.g. 2012-2019 Brasileirão is in both
  // Brasileirao_Matches.csv and novo_campeonato_brasileiro.csv). Collapse
  // exact duplicates (same date, teams, score, competition) so standings
  // and averages count each real match once.
  const seen = new Set<string>();
  result.matches = result.matches.filter((m) => {
    const key = `${m.homeId}|${m.awayId}|${m.homeGoals}-${m.awayGoals}|${m.competition}|${m.season}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  result.matches.sort((a, b) => (a.date?.getTime() ?? 0) - (b.date?.getTime() ?? 0));
  return result;
}
