/**
 * DataStore: loads all six Kaggle CSVs into unified Match/Player records and
 * builds the lookup indexes used by the query engine.
 *
 * Loading is synchronous and one-shot; the datasets total ~20MB so this is
 * fast (well under the 2s query budget). Indexes are keyed by normalized
 * team names so name variations match consistently.
 */

import * as fs from "node:fs";
import * as path from "node:path";
import { parseCsv, rowToObject, toInt, toFloat } from "./csv.js";
import { normalizeTeamName, normalizeDate, normalizeTime, teamMatches } from "./normalize.js";
import type { Competition, Match, Player } from "./types.js";

const DATA_DIR_DEFAULT = path.resolve(new URL("..", import.meta.url).pathname, "data", "kaggle");

interface LoadedFile {
  file: string;
  competition: Competition;
  matches: Match[];
  players: Player[];
}

export class DataStore {
  matches: Match[] = [];
  players: Player[] = [];

  /** normalized team name -> matches involving that team (as home or away) */
  byTeam: Map<string, Match[]> = new Map();
  /** raw team name -> normalized team name (for suggestions / listing) */
  teamNameMap: Map<string, string> = new Map();
  /** competition -> matches */
  byCompetition: Map<Competition, Match[]> = new Map();
  /** season -> matches */
  bySeason: Map<number, Match[]> = new Map();

  loadStats: Record<string, number> = {};
  /** Dedup keys: the two Brasileirão files overlap heavily (2012-2019). */
  private seenMatchKeys: Set<string> = new Set();
  duplicateMatchesSkipped = 0;

  constructor(public dataDir: string = DATA_DIR_DEFAULT) {}

  load(): this {
    this.loadFile("Brasileirao_Matches.csv", "brasileirao", this.mapBrasileirao);
    this.loadFile("Brazilian_Cup_Matches.csv", "copa_do_brasil", this.mapCup);
    this.loadFile("Libertadores_Matches.csv", "libertadores", this.mapLibertadores);
    this.loadFile("BR-Football-Dataset.csv", "extended", this.mapExtended);
    this.loadFile("novo_campeonato_brasileiro.csv", "brasileirao", this.mapHistoric);
    this.loadFile("fifa_data.csv", "extended", this.mapFifaPlayers);
    this.buildIndexes();
    return this;
  }

  private loadFile(file: string, competition: Competition, mapper: (row: Record<string, string>, idx: number) => Match | Player | null): void {
    const p = path.join(this.dataDir, file);
    if (!fs.existsSync(p)) {
      this.loadStats[file] = 0;
      return;
    }
    const table = parseCsv(fs.readFileSync(p, "utf8"));
    let count = 0;
    table.rows.forEach((r, i) => {
      const obj = rowToObject(table.headers, r);
      const rec = mapper.call(this, obj, i);
      if (!rec) return;
      count++;
      if ("homeTeam" in rec) {
        this.addMatch(rec as Match);
      } else {
        this.players.push(rec as Player);
      }
    });
    this.loadStats[file] = count;
  }

  private addMatch(m: Match): void {
    // Matches without scores are unusable for any query; drop them.
    if (m.homeGoals === null || m.awayGoals === null) return;
    // Dedup across files: the same fixture can appear in both Brasileirão
    // sources (and elsewhere). First file loaded wins (Brasileirao_Matches
    // is richer: state suffixes, rounds).
    const key = [
      m.competition,
      m.season ?? "",
      m.date ?? "",
      normalizeTeamName(m.homeTeam),
      normalizeTeamName(m.awayTeam),
      `${m.homeGoals}-${m.awayGoals}`,
    ].join("|");
    if (this.seenMatchKeys.has(key)) {
      this.duplicateMatchesSkipped++;
      return;
    }
    this.seenMatchKeys.add(key);
    this.matches.push(m);
    for (const raw of [m.homeTeam, m.awayTeam]) {
      const key2 = normalizeTeamName(raw);
      if (key2) this.teamNameMap.set(raw, key2);
    }
  }

  private buildIndexes(): void {
    this.byTeam = new Map();
    for (const m of this.matches) {
      for (const key of new Set([normalizeTeamName(m.homeTeam), normalizeTeamName(m.awayTeam)].filter(Boolean))) {
        const list = this.byTeam.get(key);
        if (list) list.push(m);
        else this.byTeam.set(key, [m]);
      }
    }
    this.byCompetition = new Map();
    this.bySeason = new Map();
    for (const m of this.matches) {
      const cl = this.byCompetition.get(m.competition);
      if (cl) cl.push(m);
      else this.byCompetition.set(m.competition, [m]);
      if (m.season !== null) {
        const sl = this.bySeason.get(m.season);
        if (sl) sl.push(m);
        else this.bySeason.set(m.season, [m]);
      }
    }
  }

  // ---- per-file mappers -------------------------------------------------

  private mapBrasileirao(row: Record<string, string>): Match | null {
    const home = row.home_team, away = row.away_team;
    if (!home || !away) return null;
    return {
      id: `BRA-${row.season ?? ""}-${home}-${away}-${row.datetime ?? ""}`,
      competition: "brasileirao",
      competitionLabel: "Brasileirão Serie A",
      date: normalizeDate(row.datetime),
      time: normalizeTime(row.datetime),
      season: toInt(row.season),
      round: row.round ?? null,
      stage: null,
      homeTeam: home,
      awayTeam: away,
      homeGoals: toInt(row.home_goal),
      awayGoals: toInt(row.away_goal),
      homeState: row.home_team_state ?? null,
      awayState: row.away_team_state ?? null,
      sourceFile: "Brasileirao_Matches.csv",
    };
  }

  private mapCup(row: Record<string, string>): Match | null {
    const home = row.home_team, away = row.away_team;
    if (!home || !away) return null;
    return {
      id: `CUP-${row.season ?? ""}-${home}-${away}-${row.datetime ?? ""}`,
      competition: "copa_do_brasil",
      competitionLabel: "Copa do Brasil",
      date: normalizeDate(row.datetime),
      time: normalizeTime(row.datetime),
      season: toInt(row.season),
      round: row.round ?? null,
      stage: null,
      homeTeam: home,
      awayTeam: away,
      homeGoals: toInt(row.home_goal),
      awayGoals: toInt(row.away_goal),
      sourceFile: "Brazilian_Cup_Matches.csv",
    };
  }

  private mapLibertadores(row: Record<string, string>): Match | null {
    const home = row.home_team, away = row.away_team;
    if (!home || !away) return null;
    return {
      id: `LIB-${row.season ?? ""}-${home}-${away}-${row.datetime ?? ""}`,
      competition: "libertadores",
      competitionLabel: "Copa Libertadores",
      date: normalizeDate(row.datetime),
      time: normalizeTime(row.datetime),
      season: toInt(row.season),
      round: null,
      stage: row.stage ?? null,
      homeTeam: home,
      awayTeam: away,
      homeGoals: toInt(row.home_goal),
      awayGoals: toInt(row.away_goal),
      sourceFile: "Libertadores_Matches.csv",
    };
  }

  private mapExtended(row: Record<string, string>): Match | null {
    const home = row.home, away = row.away;
    if (!home || !away) return null;
    const label = row.tournament ?? "";
    return {
      id: `EXT-${label}-${home}-${away}-${row.date ?? ""}`,
      competition: "extended",
      competitionLabel: label,
      date: normalizeDate(row.date),
      time: normalizeTime(row.time),
      season: row.date ? toInt((row.date as string).slice(0, 4)) : null,
      round: null,
      stage: null,
      homeTeam: home,
      awayTeam: away,
      homeGoals: toInt(row.home_goal),
      awayGoals: toInt(row.away_goal),
      sourceFile: "BR-Football-Dataset.csv",
      extra: {
        home_corner: toFloat(row.home_corner),
        away_corner: toFloat(row.away_corner),
        home_attack: toFloat(row.home_attack),
        away_attack: toFloat(row.away_attack),
        home_shots: toFloat(row.home_shots),
        away_shots: toFloat(row.away_shots),
        ht_result: row.ht_result ?? null,
        at_result: row.at_result ?? null,
        total_corners: toFloat(row.total_corners),
      },
    };
  }

  private mapHistoric(row: Record<string, string>): Match | null {
    const home = row.Equipe_mandante, away = row.Equipe_visitante;
    if (!home || !away) return null;
    return {
      id: `HIS-${row.ID ?? ""}`,
      competition: "brasileirao",
      competitionLabel: "Brasileirão (histórico 2003-2019)",
      date: normalizeDate(row.Data),
      time: null,
      season: toInt(row.Ano),
      round: row.Rodada ?? null,
      stage: null,
      homeTeam: home,
      awayTeam: away,
      homeGoals: toInt(row.Gols_mandante),
      awayGoals: toInt(row.Gols_visitante),
      homeState: row.Mandante_UF ?? null,
      awayState: row.Visitante_UF ?? null,
      venue: row.Arena || null,
      sourceFile: "novo_campeonato_brasileiro.csv",
    };
  }

  private mapFifaPlayers(row: Record<string, string>): Player | null {
    const name = row.Name;
    if (!name) return null;
    return {
      id: toInt(row.ID),
      name,
      age: toInt(row.Age),
      nationality: row.Nationality ?? "",
      overall: toInt(row.Overall),
      potential: toInt(row.Potential),
      club: row.Club ?? "",
      position: row.Position ?? "",
      jerseyNumber: toInt(row["Jersey Number"]),
      height: row.Height ?? "",
      weight: row.Weight ?? "",
      value: row.Value ?? "",
      wage: row.Wage ?? "",
      preferredFoot: row["Preferred Foot"] ?? "",
      skillMoves: toInt(row["Skill Moves"]),
      weakFoot: toInt(row["Weak Foot"]),
      internationalReputation: toInt(row["International Reputation"]),
    };
  }

  // ---- query helpers ----------------------------------------------------

  /** All matches involving a team (name variations handled via normalization). */
  getMatchesForTeam(query: string): Match[] {
    const key = normalizeTeamName(query);
    const indexed = this.byTeam.get(key);
    if (indexed) return indexed;
    // Fallback: scan with the fuzzy matcher (handles partial/long names).
    return this.matches.filter((m) => teamMatches(m.homeTeam, query) || teamMatches(m.awayTeam, query));
  }

  listTeamNames(): string[] {
    return [...new Set(this.matches.flatMap((m) => [m.homeTeam, m.awayTeam]))].sort();
  }

  listKnownTeams(): string[] {
    return [...new Set(this.byTeam.keys())].filter(Boolean).sort();
  }
}