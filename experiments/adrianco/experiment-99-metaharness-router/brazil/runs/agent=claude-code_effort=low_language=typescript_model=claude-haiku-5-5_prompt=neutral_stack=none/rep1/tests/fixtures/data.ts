/** Small in-memory fixtures for query tests (no CSV I/O). */
import { normalizeTeam } from "../../src/normalize.js";
import { COMPETITIONS } from "../../src/loader.js";
import type { Match, Player } from "../../src/types.js";

function match(
  id: string, date: string, home: string, away: string,
  homeGoals: number, awayGoals: number, competition = COMPETITIONS.brasileirao,
): Match {
  return {
    id, date, season: Number(date.slice(0, 4)), competition,
    home, away, homeKey: normalizeTeam(home), awayKey: normalizeTeam(away),
    homeGoals, awayGoals, source: "fixture",
  };
}

export const matches: Match[] = [
  match("1", "2023-09-03", "Flamengo", "Fluminense", 2, 1),
  match("2", "2023-05-28", "Fluminense", "Flamengo", 1, 0),
  match("3", "2023-06-02", "Flamengo", "Fluminense", 2, 0, COMPETITIONS.copaDoBrasil),
  match("4", "2022-08-01", "Corinthians", "Palmeiras", 0, 0),
  match("5", "2022-07-01", "Corinthians", "Santos", 3, 1),
  match("6", "2022-06-01", "Corinthians", "Fortaleza", 2, 0),
  match("7", "2022-05-01", "Santos", "Corinthians", 0, 2),
  match("8", "2022-04-01", "Palmeiras", "Santos", 4, 0),
  match("9", "2012-05-27", "Santos", "Bolivar", 8, 0, COMPETITIONS.libertadores),
  match("10", "2015-09-13", "Palmeiras", "Sao Paulo", 6, 0),
];

export const players: Player[] = [
  { id: "1", name: "Neymar Jr", age: 27, nationality: "Brazil", overall: 92, potential: 92, club: "Paris Saint-Germain", position: "LW" },
  { id: "2", name: "Alisson", age: 25, nationality: "Brazil", overall: 89, potential: 91, club: "Liverpool", position: "GK" },
  { id: "3", name: "Gabriel Barbosa", age: 22, nationality: "Brazil", overall: 80, potential: 84, club: "Flamengo", position: "ST" },
  { id: "4", name: "Diego", age: 30, nationality: "Brazil", overall: 79, potential: 79, club: "Flamengo", position: "CAM" },
  { id: "5", name: "Lucas Paqueta", age: 21, nationality: "Brazil", overall: 75, potential: 84, club: "Flamengo", position: "CM" },
  { id: "6", name: "Lionel Messi", age: 31, nationality: "Argentina", overall: 94, potential: 94, club: "FC Barcelona", position: "RF" },
];
