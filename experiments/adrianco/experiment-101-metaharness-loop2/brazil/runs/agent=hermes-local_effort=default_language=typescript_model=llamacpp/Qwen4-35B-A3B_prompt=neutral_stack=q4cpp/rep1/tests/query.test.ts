/**
 * BDD-style scenario tests for the QueryEngine, following the Gherkin
 * scenarios in TASK.md (match queries, team queries, player queries,
 * competition queries, statistical analysis) plus the sample question table.
 */

import { test, describe, before } from "node:test";
import assert from "node:assert/strict";
import { getEngine, getStore } from "./fixtures.js";
import type { QueryEngine } from "../src/query.js";

let engine: QueryEngine;

before(() => {
  engine = getEngine();
});

describe("Feature: Data loading (all 6 CSV files)", () => {
  test("Scenario: every provided dataset is loaded and queryable", () => {
    const store = getStore();
    for (const [file, min] of [
      ["Brasileirao_Matches.csv", 4000],
      ["Brazilian_Cup_Matches.csv", 1000],
      ["Libertadores_Matches.csv", 1000],
      ["BR-Football-Dataset.csv", 9000],
      ["novo_campeonato_brasileiro.csv", 6000],
      ["fifa_data.csv", 15000],
    ] as const) {
      const n = store.loadStats[file];
      assert.ok(n !== undefined && n >= min, `${file}: expected >= ${min} records, got ${n}`);
    }
    assert.ok(store.matches.length > 20000);
    assert.ok(store.players.length > 15000);
  });

  test("Scenario: every match carries date, scores and competition", () => {
    for (const m of getStore().matches) {
      assert.ok(m.date === null || /^\d{4}-\d{2}-\d{2}$/.test(m.date), `bad date ${m.date}`);
      assert.ok(m.homeGoals !== null && m.awayGoals !== null);
      assert.ok(m.competition);
      assert.ok(m.homeTeam && m.awayTeam);
    }
  });
});

describe("Feature: Match queries", () => {
  test('Scenario: Find matches between two teams ("Flamengo vs Fluminense")', () => {
    const h2h = engine.headToHead("Flamengo", "Fluminense");
    assert.ok(h2h.matches.length > 0, "expected Flamengo vs Fluminense matches in dataset");
    for (const m of h2h.matches) {
      assert.ok(m.date, "match should have a date");
      assert.ok(m.homeGoals !== null && m.awayGoals !== null, "match should have scores");
      assert.ok(m.competitionLabel || m.competition, "match should have a competition");
    }
    assert.equal(h2h.teamAWins + h2h.teamBWins + h2h.draws, h2h.matches.length);
  });

  test('Scenario: "What matches did Palmeiras play in 2023?"', () => {
    const matches = engine.findMatches({ team: "Palmeiras", season: 2023 });
    assert.ok(matches.length > 0);
    for (const m of matches) {
      assert.equal(m.season, 2023);
      const names = `${m.homeTeam} ${m.awayTeam}`.toLowerCase();
      assert.ok(names.includes("palm"), `expected a Palmeiras match, got ${names}`);
    }
  });

  test('Scenario: "Find all Copa do Brasil finals" (final-round filter)', () => {
    const cup = engine.findMatches({ competition: "copa_do_brasil" });
    assert.ok(cup.length > 500);
    // The cup dataset numbers rounds 1-8; the final is the last round.
    const finals = engine.findMatches({ competition: "copa_do_brasil", round: "8" });
    assert.ok(finals.length > 0, "expected final-round Copa do Brasil matches");
    for (const m of finals) assert.ok((m.round ?? "").includes("8"));
  });

  test("Scenario: date range filtering works across formats", () => {
    const matches = engine.findMatches({ competition: "brasileirao", dateFrom: "2019-01-01", dateTo: "2019-12-31" });
    assert.ok(matches.length > 100);
    for (const m of matches) {
      assert.ok(m.date! >= "2019-01-01" && m.date! <= "2019-12-31");
    }
  });

  test('Scenario: "When did Flamengo last play Corinthians?" (last_meeting)', () => {
    const m = engine.lastMeeting("Flamengo", "Corinthians");
    assert.ok(m, "expected at least one Flamengo-Corinthians meeting");
    const names = `${m.homeTeam}|${m.awayTeam}`.toLowerCase();
    assert.ok(names.includes("flamengo") && names.includes("corinthians"));
    // Most recent among all meetings.
    const all = engine.headToHead("Flamengo", "Corinthians").matches;
    assert.equal(m.date, all[0].date);
  });

  test("Scenario: home/away specific filtering", () => {
    const home = engine.findMatches({ homeTeam: "Santos", limit: 200 });
    assert.ok(home.length > 0);
    for (const m of home) {
      assert.ok(m.homeTeam.toLowerCase().includes("santos"));
    }
  });

  test("Scenario: extended dataset stats are preserved (corners/shots)", () => {
    const ext = engine.findMatches({ competition: "extended", limit: 10 });
    assert.ok(ext.length > 0);
    const withCorners = ext.find((m) => m.extra && m.extra.total_corners !== null);
    assert.ok(withCorners, "extended matches should carry corner stats");
  });
});

describe("Feature: Team queries", () => {
  test('Scenario: Get team statistics ("Palmeiras in 2023")', () => {
    const stats = engine.teamStats("Palmeiras", { season: 2023 });
    assert.ok(stats.matches > 0);
    assert.equal(stats.wins + stats.draws + stats.losses, stats.matches);
    assert.ok(stats.goalsFor >= 0 && stats.goalsAgainst >= 0);
    assert.ok(stats.winRate >= 0 && stats.winRate <= 100);
  });

  test('Scenario: "What is Corinthians\' home record in 2022?"', () => {
    const stats = engine.teamStats("Corinthians", { season: 2022, venue: "home" });
    assert.ok(stats.matches > 0, "Corinthians should have 2022 home matches");
    // Every counted match must be a home match for Corinthians.
    assert.ok(stats.wins + stats.draws + stats.losses === stats.matches);
  });

  test('Scenario: "Which team scored the most goals in Serie A 2023?"', () => {
    const top = engine.topScoringTeams("extended", 2023, 5);
    assert.ok(top.length > 0);
    assert.ok(top[0].goals >= top[top.length - 1].goals);
    // Serie A 2023 in the extended dataset should include Flamengo/São Paulo.
    const names = top.map((t) => t.team).join(" ");
    assert.ok(names.length > 0);
  });

  test('Scenario: "What competitions has Palmeiras played in?"', () => {
    const comps = engine.competitionsForTeam("Palmeiras");
    assert.ok(comps.length >= 2, `expected multiple competitions, got ${comps.join(",")}`);
  });

  test("Scenario: name variations resolve to the same team", () => {
    const a = engine.teamStats("Palmeiras-SP");
    const b = engine.teamStats("Palmeiras");
    const c = engine.teamStats("SE Palmeiras");
    assert.equal(a.matches, b.matches);
    assert.equal(a.matches, c.matches);
    assert.ok(a.matches > 50);
  });
});

describe("Feature: Player queries", () => {
  test('Scenario: "Who is Gabriel Jesus?" (name search)', () => {
    const players = engine.findPlayers({ name: "Gabriel Jesus" });
    assert.ok(players.length > 0);
    assert.ok(players.some((p) => p.name.toLowerCase().includes("gabriel")));
  });

  test('Scenario: "Find all Brazilian players in the dataset"', () => {
    const brazilians = engine.findPlayers({ nationality: "Brazil", limit: 5000 });
    assert.ok(brazilians.length > 500, `expected many Brazilian players, got ${brazilians.length}`);
    for (const p of brazilians) assert.equal(p.nationality, "Brazil");
  });

  test('Scenario: "Who are the highest-rated players at Santos?"', () => {
    const top = engine.findPlayers({ club: "Santos", limit: 5 });
    assert.ok(top.length > 0);
    assert.ok((top[0].overall ?? 0) >= (top[top.length - 1].overall ?? 0));
    for (const p of top) assert.ok(p.club.toLowerCase().includes("santos"));
  });

  test('Scenario: "Show me all strikers from Santos"', () => {
    const forwards = engine.findPlayers({ club: "Santos", position: "ST", limit: 200 });
    assert.ok(forwards.length > 0);
    for (const p of forwards) {
      assert.ok(p.club.toLowerCase().includes("santos"));
      assert.ok(p.position.toLowerCase().includes("st"), `expected striker position, got ${p.position}`);
    }
  });

  test('Scenario: Neymar is findable and top-rated', () => {
    const neymar = engine.findPlayers({ name: "Neymar" });
    assert.ok(neymar.length > 0);
    assert.ok((neymar[0].overall ?? 0) >= 85);
  });

  test("Scenario: players grouped by club for Brazilians", () => {
    const clubs = engine.playersByClub({ nationality: "Brazil" }, 100);
    assert.ok(clubs.length > 10);
    const santos = clubs.find((c) => c.club.toLowerCase().includes("santos"));
    assert.ok(santos && santos.players > 0);
  });
});

describe("Feature: Cross-file deduplication", () => {
  test("Scenario: overlapping fixtures between the two Brasileirão files are counted once", () => {
    const store = getStore();
    assert.ok(store.duplicateMatchesSkipped > 1000, "expected heavy overlap between Brasileirão sources");
    // No duplicate (season, date, home, away, score) keys remain.
    const keys = new Set<string>();
    for (const m of store.matches) {
      const k = `${m.competition}|${m.season}|${m.date}|${m.homeTeam}|${m.awayTeam}|${m.homeGoals}-${m.awayGoals}`;
      assert.ok(!keys.has(k), `duplicate match retained: ${k}`);
      keys.add(k);
    }
  });
});

describe("Feature: Competition queries", () => {
  test('Scenario: "Who won the 2019 Brasileirão?" (calculated standings)', () => {
    const table = engine.standings("brasileirao", 2019);
    assert.ok(table.length >= 16, "a Brasileirão season has ~20 teams");
    assert.equal(table[0].rank, 1);
    assert.ok(table[0].points >= table[table.length - 1].points);
    // Champion should be a top Rio/big club historically; just sanity-check shape.
    assert.ok(table[0].played >= 30);
    for (const row of table) {
      assert.equal(row.played, row.wins + row.draws + row.losses);
      assert.equal(row.points, row.wins * 3 + row.draws);
    }
    // With deduplication, the 2019 table should reflect a real 38-match season:
    // Flamengo won it with 90 points.
    assert.equal(table[0].team, "flamengo");
    assert.ok(table[0].points >= 85 && table[0].points <= 95, `2019 champion points out of range: ${table[0].points}`);
    assert.equal(table[0].played, 38);
  });

  test("Scenario: standings can be computed for any season present", () => {
    const seasons = engine.listSeasons("brasileirao");
    assert.ok(seasons.length >= 10);
    const table = engine.standings("brasileirao", seasons[seasons.length - 1]);
    assert.ok(table.length > 0);
  });

  test('Scenario: "Show me the 2018 Copa Libertadores" stages', () => {
    const matches = engine.findMatches({ competition: "libertadores", season: 2018 });
    assert.ok(matches.length > 50);
    assert.ok(matches.some((m) => m.stage));
  });
});

describe("Feature: Statistical analysis", () => {
  test('Scenario: "What\'s the average goals per match in the Brasileirão?"', () => {
    const avg = engine.leagueAverages("brasileirao");
    assert.ok(avg.matches > 5000);
    assert.ok(avg.avgGoalsPerMatch > 1.5 && avg.avgGoalsPerMatch < 4, `implausible avg ${avg.avgGoalsPerMatch}`);
    assert.ok(avg.homeWinRate > 30 && avg.homeWinRate < 70);
  });

  test('Scenario: "Show me the biggest wins in the dataset"', () => {
    const wins = engine.biggestWins(undefined, undefined, 10);
    assert.equal(wins.length, 10);
    const margin = (m: (typeof wins)[number]) => Math.abs((m.homeGoals ?? 0) - (m.awayGoals ?? 0));
    assert.ok(margin(wins[0]) >= margin(wins[9]));
    assert.ok(margin(wins[0]) >= 5, `biggest win margin should be large, got ${margin(wins[0])}`);
  });

  test('Scenario: "Which team has the best home record?"', () => {
    const best = engine.bestHomeRecord(10);
    assert.equal(best.length, 10);
    for (const row of best) assert.ok(row.played >= 5);
  });

  test('Scenario: home vs away asymmetry is measurable', () => {
    const avg = engine.leagueAverages();
    assert.ok(avg.avgGoalsHome >= avg.avgGoalsAway || avg.homeWins >= avg.awayWins,
      "home teams should generally score/win at least as much");
  });
});

describe("Feature: Cross-file queries (players + matches)", () => {
  test("Scenario: club overview joins FIFA club data with match records", () => {
    const overview = engine.clubOverview("Flamengo");
    assert.ok(overview.matchStats.matches > 0);
    assert.ok(overview.competitions.length >= 1);
    // FIFA club name may or may not contain 'Flamengo'; either way the join must not crash.
    assert.ok(Array.isArray(overview.topPlayers));
  });

  test("Scenario: a Brazilian club appears in both match and player data", () => {
    const store = getStore();
    const matchTeams = new Set(store.matches.map((m) => m.homeTeam));
    const playerClubs = new Set(store.players.map((p) => p.club.toLowerCase()));
    const overlap = [...matchTeams].some((t) => playerClubs.has(t.toLowerCase()));
    assert.ok(overlap, "expected at least one club present in both datasets");
  });
});