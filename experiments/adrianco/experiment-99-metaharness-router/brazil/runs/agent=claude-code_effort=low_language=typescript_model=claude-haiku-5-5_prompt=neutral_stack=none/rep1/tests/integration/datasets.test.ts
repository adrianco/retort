/**
 * Feature: Dataset coverage (real CSV files in data/kaggle)
 */
import { describe, it, expect, beforeAll } from "vitest";
import { existsSync, readdirSync } from "node:fs";
import path from "node:path";
import { loadAll, DEFAULT_DATA_DIR, COMPETITIONS } from "../../src/loader.js";
import * as q from "../../src/queries.js";
import type { SoccerData } from "../../src/loader.js";

const DATA_DIR = process.env.SOCCER_DATA_DIR ?? DEFAULT_DATA_DIR;
const hasData = existsSync(path.join(DATA_DIR, "fifa_data.csv"));

describe.skipIf(!hasData)("Feature: Dataset coverage", () => {
  let data: SoccerData;
  let loadMs = 0;

  beforeAll(() => {
    const t0 = performance.now();
    data = loadAll(DATA_DIR);
    loadMs = performance.now() - t0;
  });

  it("Scenario: all six provided CSV files are present", () => {
    const files = readdirSync(DATA_DIR);
    for (const f of [
      "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
      "BR-Football-Dataset.csv", "novo_campeonato_brasileiro.csv", "fifa_data.csv",
    ]) {
      expect(files).toContain(f);
    }
  });

  it("Scenario: match and player data load from every file", () => {
    // Then every match source contributes rows to the combined set
    const sources = new Set(data.matches.map((m) => m.source));
    expect(sources).toEqual(new Set([
      "novo_campeonato_brasileiro.csv", "Brasileirao_Matches.csv", "BR-Football-Dataset.csv",
      "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
    ]));
    expect(data.players.length).toBeGreaterThan(18000);
  });

  it("Scenario: deduplication leaves fewer matches than the raw row total", () => {
    // Raw: 4180 + 1337 + 1255 + 10296 (BR-Football, filtered) + 6886 rows across files
    expect(data.matches.length).toBeGreaterThan(15000);
    expect(data.matches.length).toBeLessThan(4180 + 1337 + 1255 + 10296 + 6886);
  });

  it("Scenario: Flamengo vs Fluminense derby is findable with scores", () => {
    const r = q.findMatches(data.matches, { team: "Flamengo", opponent: "Fluminense", limit: 5 });
    expect(r.total).toBeGreaterThan(10);
    expect(r.matches[0]).toMatchObject({ homeKey: expect.any(String), competition: expect.any(String) });
  });

  it("Scenario: Brazilian players and team names resolve across accented and state-suffixed forms", () => {
    expect(q.resolveTeam(data.matches, "Sao Paulo")).toBe("sao paulo");
    expect(q.resolveTeam(data.matches, "São Paulo")).toBe("sao paulo");
    expect(q.resolveTeam(data.matches, "Palmeiras-SP")).toBe("palmeiras");
    const brazilians = q.searchPlayers(data.players, { nationality: "Brazil", limit: 5 });
    expect(brazilians.length).toBe(5);
  });

  it("Scenario: a 2019 Brasileirão table is produced from results", () => {
    const table = q.standings(data.matches, { season: 2019 });
    expect(table.length).toBeGreaterThanOrEqual(20);
    expect(table[0].points).toBeGreaterThanOrEqual(table[1].points);
  });

  it("Scenario: simple lookups and aggregates respond quickly", () => {
    expect(loadMs).toBeLessThan(10_000);
    const t0 = performance.now();
    q.teamRecord(data.matches, "Corinthians", { season: 2022 });
    q.matchStats(data.matches, { competition: COMPETITIONS.brasileirao });
    expect(performance.now() - t0).toBeLessThan(5000);
  });
});
