import { readFileSync } from "node:fs";
import path from "node:path";
import { parseCsv } from "./csv.js";
import { parseDate, yearOf } from "./dates.js";
import { cleanTeamName, normalizeTeam } from "./normalize.js";
import type { Match, Player } from "./types.js";

export const COMPETITIONS = {
  brasileirao: "Brasileirão Série A",
  brasileiraoB: "Brasileirão Série B",
  brasileiraoC: "Brasileirão Série C",
  copaDoBrasil: "Copa do Brasil",
  libertadores: "Copa Libertadores",
} as const;

export const DEFAULT_DATA_DIR = path.resolve(process.cwd(), "data", "kaggle");

interface RawMatch {
  date: string;
  season?: number;
  competition: string;
  round?: string;
  stage?: string;
  home: string;
  away: string;
  homeGoals: string;
  awayGoals: string;
  id?: string;
}

interface SourceSpec {
  file: string;
  parse: (row: Record<string, string>, index: number) => RawMatch | null;
}

const BR_FOOTBALL_COMPETITIONS: Record<string, string> = {
  "Serie A": COMPETITIONS.brasileirao,
  "Serie B": COMPETITIONS.brasileiraoB,
  "Serie C": COMPETITIONS.brasileiraoC,
  "Copa do Brasil": COMPETITIONS.copaDoBrasil,
};

/** Each source is listed in precedence order; overlapping rows from later sources are dropped. */
const MATCH_SOURCES: SourceSpec[] = [
  {
    file: "novo_campeonato_brasileiro.csv",
    parse: (r, i) => ({
      id: r["ID"] || `novo-${i}`,
      date: r["Data"],
      season: Number(r["Ano"]) || undefined,
      competition: COMPETITIONS.brasileirao,
      round: r["Rodada"],
      home: r["Equipe_mandante"],
      away: r["Equipe_visitante"],
      homeGoals: r["Gols_mandante"],
      awayGoals: r["Gols_visitante"],
    }),
  },
  {
    file: "Brasileirao_Matches.csv",
    parse: (r, i) => ({
      id: `brasileirao-${i}`,
      date: r["datetime"],
      season: Number(r["season"]) || undefined,
      competition: COMPETITIONS.brasileirao,
      round: r["round"],
      home: r["home_team"],
      away: r["away_team"],
      homeGoals: r["home_goal"],
      awayGoals: r["away_goal"],
    }),
  },
  {
    file: "BR-Football-Dataset.csv",
    parse: (r, i) => {
      const competition = BR_FOOTBALL_COMPETITIONS[r["tournament"]];
      if (!competition) return null;
      return {
        id: `brfootball-${i}`,
        date: r["date"],
        competition,
        home: r["home"],
        away: r["away"],
        homeGoals: r["home_goal"],
        awayGoals: r["away_goal"],
      };
    },
  },
  {
    file: "Brazilian_Cup_Matches.csv",
    parse: (r, i) => ({
      id: `cup-${i}`,
      date: r["datetime"],
      season: Number(r["season"]) || undefined,
      competition: COMPETITIONS.copaDoBrasil,
      round: r["round"],
      home: r["home_team"],
      away: r["away_team"],
      homeGoals: r["home_goal"],
      awayGoals: r["away_goal"],
    }),
  },
  {
    file: "Libertadores_Matches.csv",
    parse: (r, i) => ({
      id: `libertadores-${i}`,
      date: r["datetime"],
      season: Number(r["season"]) || undefined,
      competition: COMPETITIONS.libertadores,
      stage: r["stage"],
      home: r["home_team"],
      away: r["away_team"],
      homeGoals: r["home_goal"],
      awayGoals: r["away_goal"],
    }),
  },
];

function readCsv(dir: string, file: string): Record<string, string>[] {
  return parseCsv(readFileSync(path.join(dir, file), "utf8"));
}

/**
 * Loads and normalizes all match files. Sources overlap heavily (e.g. the 2012-2019 Brasileirão
 * appears in three files), so each competition-season is taken from the highest-precedence
 * source that covers it. Rows with unparseable dates or missing scores are skipped.
 */
export function loadMatches(dir: string = DEFAULT_DATA_DIR): Match[] {
  const claimed = new Map<string, string>(); // "competition|season" -> source file
  const matches: Match[] = [];

  for (const source of MATCH_SOURCES) {
    const rows = readCsv(dir, source.file);
    const parsed: Match[] = [];
    rows.forEach((row, index) => {
      const raw = source.parse(row, index);
      if (!raw) return;
      const date = parseDate(raw.date);
      const homeGoals = toGoals(raw.homeGoals);
      const awayGoals = toGoals(raw.awayGoals);
      if (!date || homeGoals === null || awayGoals === null || !raw.home || !raw.away) return;
      parsed.push({
        id: raw.id ?? `${source.file}-${index}`,
        date,
        season: raw.season ?? yearOf(date),
        competition: raw.competition,
        round: raw.round || undefined,
        stage: raw.stage || undefined,
        home: cleanTeamName(raw.home),
        away: cleanTeamName(raw.away),
        homeKey: normalizeTeam(raw.home),
        awayKey: normalizeTeam(raw.away),
        homeGoals,
        awayGoals,
        source: source.file,
      });
    });

    for (const m of parsed) {
      const slot = `${m.competition}|${m.season}`;
      const owner = claimed.get(slot) ?? source.file;
      claimed.set(slot, owner);
      if (owner === source.file) matches.push(m);
    }
  }

  return matches.sort((a, b) => a.date.localeCompare(b.date));
}

/** Loads the FIFA player table. */
export function loadPlayers(dir: string = DEFAULT_DATA_DIR): Player[] {
  return readCsv(dir, "fifa_data.csv").map((r, index) => ({
    id: r["ID"] || String(index),
    name: r["Name"],
    age: Number(r["Age"]) || 0,
    nationality: r["Nationality"],
    overall: Number(r["Overall"]) || 0,
    potential: Number(r["Potential"]) || 0,
    club: r["Club"],
    position: r["Position"],
    jerseyNumber: numberOrUndefined(r["Jersey Number"]),
    height: r["Height"] || undefined,
    weight: r["Weight"] || undefined,
    preferredFoot: r["Preferred Foot"] || undefined,
  }));
}

function toGoals(v: string): number | null {
  if (v === "") return null;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? Math.trunc(n) : null;
}

function numberOrUndefined(v: string): number | undefined {
  const n = Number(v);
  return v !== "" && Number.isFinite(n) ? n : undefined;
}

export interface SoccerData {
  matches: Match[];
  players: Player[];
}

export function loadAll(dir: string = DEFAULT_DATA_DIR): SoccerData {
  return { matches: loadMatches(dir), players: loadPlayers(dir) };
}
