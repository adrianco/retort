/**
 * Feature: Match, team, standings and player queries (in-memory fixtures)
 */
import { describe, it, expect } from "vitest";
import * as q from "../../src/queries.js";
import { matches, players } from "../fixtures/data.js";

describe("Feature: Match queries", () => {
  it("Scenario: find matches between two teams, most recent first, with scores and competition", () => {
    // Given the fixture matches
    // When I search for Flamengo vs Fluminense
    const r = q.findMatches(matches, { team: "Flamengo", opponent: "Fluminense" });
    // Then I get all three meetings, newest first
    expect(r.total).toBe(3);
    expect(r.matches.map((m) => m.id)).toEqual(["1", "3", "2"]);
    // And each has date, score and competition
    expect(r.matches[0]).toMatchObject({ date: "2023-09-03", homeGoals: 2, awayGoals: 1, competition: "Brasileirão Série A" });
  });

  it("Scenario: filter by competition using an unaccented name", () => {
    const r = q.findMatches(matches, { team: "Flamengo", competition: "Copa do Brasil" });
    expect(r.matches.map((m) => m.id)).toEqual(["3"]);
  });

  it("Scenario: filter by season and date range", () => {
    expect(q.findMatches(matches, { season: 2022 }).total).toBe(5);
    expect(q.findMatches(matches, { dateFrom: "2022-06-01", dateTo: "2022-07-31" }).total).toBe(2);
  });
});

describe("Feature: Team statistics", () => {
  it("Scenario: team record in a season with win rate", () => {
    // When I request Corinthians' record in 2022
    const rec = q.teamRecord(matches, "Corinthians", { season: 2022 });
    // Then I receive wins, draws, losses, goals and win rate
    expect(rec).toMatchObject({
      played: 4, wins: 3, draws: 1, losses: 0, goalsFor: 7, goalsAgainst: 1, winRate: 75,
    });
  });

  it("Scenario: home-only record", () => {
    const rec = q.teamRecord(matches, "Corinthians", { season: 2022, venue: "home" });
    expect(rec).toMatchObject({ played: 3, wins: 2, draws: 1 });
    const away = q.teamRecord(matches, "Corinthians", { season: 2022, venue: "away" });
    expect(away).toMatchObject({ played: 1, wins: 1, draws: 0 });
  });

  it("Scenario: unknown team returns null", () => {
    expect(q.teamRecord(matches, "Nonexistent FC")).toBeNull();
  });
});

describe("Feature: Head-to-head", () => {
  it("Scenario: compare Palmeiras and Santos head-to-head", () => {
    // Given Palmeiras and Santos met once in the fixtures
    const h = q.headToHead(matches, "Palmeiras", "Santos");
    // Then the record is reported from the first team's perspective
    expect(h).toMatchObject({ teamA: "Palmeiras", teamB: "Santos", played: 1, winsA: 1, winsB: 0, draws: 0 });
  });

  it("Scenario: same team twice or unknown team yields null", () => {
    expect(q.headToHead(matches, "Palmeiras", "Palmeiras")).toBeNull();
    expect(q.headToHead(matches, "Palmeiras", "Unknown")).toBeNull();
  });
});

describe("Feature: Standings", () => {
  it("Scenario: league table computed from results with 3/1/0 points", () => {
    // When I compute the 2022 Brasileirão table
    const table = q.standings(matches, { season: 2022 });
    // Then teams are ordered by points, with goal difference as tiebreak
    expect(table[0]).toMatchObject({ position: 1, team: "Corinthians", points: 10, played: 4 });
    const palmeiras = table.find((r) => r.team === "Palmeiras");
    expect(palmeiras).toMatchObject({ points: 4, goalDiff: 4 });
  });

  it("Scenario: a season with no matches yields an empty table", () => {
    expect(q.standings(matches, { season: 1999 })).toEqual([]);
  });
});

describe("Feature: Aggregate match statistics", () => {
  it("Scenario: average goals per match and biggest wins", () => {
    const s = q.matchStats(matches, { competition: "Libertadores" });
    expect(s.matches).toBe(1);
    expect(s.averageGoalsPerMatch).toBe(8);
    expect(s.biggestWins[0]).toMatchObject({ home: "Santos", away: "Bolivar" });
  });

  it("Scenario: home/draw/away rates across the whole fixture set", () => {
    const s = q.matchStats(matches, { competition: "Brasileirão" });
    expect(s.matches).toBe(8);
    expect(s.homeWinRate + s.drawRate + s.awayWinRate).toBeCloseTo(100, 0);
    expect(s.drawRate).toBe(12.5);
  });
});

describe("Feature: Player queries", () => {
  it("Scenario: find Brazilian players sorted by overall", () => {
    const r = q.searchPlayers(players, { nationality: "brazil", sortBy: "overall" });
    expect(r.map((p) => p.name)).toEqual(["Neymar Jr", "Alisson", "Gabriel Barbosa", "Diego", "Lucas Paqueta"]);
  });

  it("Scenario: forwards at a club, matched by club substring", () => {
    const r = q.searchPlayers(players, { club: "flamengo", positionGroup: "forward" });
    expect(r.map((p) => p.name)).toEqual(["Gabriel Barbosa"]);
  });

  it("Scenario: name search ignores accents and case", () => {
    expect(q.searchPlayers(players, { name: "PAQUETA" })).toHaveLength(1);
  });

  it("Scenario: club summary with average overall", () => {
    const rows = q.clubSummary(players, { nationality: "Brazil", minCount: 2 });
    expect(rows).toEqual([{ club: "Flamengo", players: 3, averageOverall: 78 }]);
  });
});
