/**
 * MCP protocol integration test: spins up the real server over an in-memory
 * transport, performs the MCP handshake, lists tools, and calls several
 * tools end-to-end — proving the server is a working MCP server, not just
 * a library.
 */

import { test, describe, before, after } from "node:test";
import assert from "node:assert/strict";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { DataStore } from "../src/store.js";
import { QueryEngine } from "../src/query.js";
import { createServer } from "../src/server.js";
import { getEngine, getStore } from "./fixtures.js";

function textOf(res: unknown): string {
  const content = (res as { content?: Array<{ type?: string; text?: string }> }).content ?? [];
  const first = content[0] as { text?: string } | undefined;
  return first?.text ?? "";
}

describe("Feature: MCP server protocol", () => {
  let client: Client;
  let server: ReturnType<typeof createServer>;

  before(async () => {
    // Reuse the shared loaded store for speed.
    getEngine();
    const store = getStore();
    const engine = new QueryEngine(store);
    server = createServer(store, engine);
    const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair();
    client = new Client({ name: "test-client", version: "1.0.0" });
    await Promise.all([server.connect(serverTransport), client.connect(clientTransport)]);
  });

  after(async () => {
    await client.close();
    await server.close();
  });

  test("Scenario: MCP handshake succeeds and server identifies itself", async () => {
    const info = client.getServerVersion();
    assert.ok(info);
    assert.equal(info.name, "brazilian-soccer-mcp");
  });

  test("Scenario: all required tool categories are exposed", async () => {
    const { tools } = await client.listTools();
    const names = tools.map((t) => t.name);
    const required = [
      "find_matches",
      "last_meeting",
      "head_to_head",
      "team_stats",
      "top_scoring_teams",
      "competitions_for_team",
      "find_players",
      "players_by_club",
      "club_overview",
      "standings",
      "list_seasons",
      "league_averages",
      "biggest_wins",
      "best_home_record",
      "dataset_info",
    ];
    for (const name of required) {
      assert.ok(names.includes(name), `missing tool: ${name}`);
    }
  });

  test('Scenario: tool call "find_matches" returns formatted match data', async () => {
    const res = await client.callTool({
      name: "find_matches",
      arguments: { team: "Flamengo", competition: "brasileirao", season: 2019, limit: 5 },
    });
    assert.notEqual(res.isError, true);
    const text = textOf(res);
    const data = JSON.parse(text);
    assert.ok(data.count > 0);
    assert.ok(data.matches.length <= 5);
    const m = data.matches[0];
    assert.ok(m.date && m.homeTeam && m.awayTeam && m.score);
  });

  test('Scenario: tool call "head_to_head" gives win/draw totals', async () => {
    const res = await client.callTool({
      name: "head_to_head",
      arguments: { teamA: "Palmeiras", teamB: "Santos" },
    });
    const data = JSON.parse(textOf(res));
    assert.ok(data.matches.length > 0);
    assert.equal(data.teamAWins + data.teamBWins + data.draws, data.matches.length);
  });

  test('Scenario: tool call "find_players" filters Brazilian players', async () => {
    const res = await client.callTool({
      name: "find_players",
      arguments: { nationality: "Brazil", minOverall: 85, limit: 10 },
    });
    const data = JSON.parse(textOf(res));
    assert.ok(data.count > 0);
    for (const p of data.players) {
      assert.equal(p.nationality, "Brazil");
      assert.ok(p.overall >= 85);
    }
  });

  test('Scenario: tool call "standings" computes a league table', async () => {
    const res = await client.callTool({
      name: "standings",
      arguments: { competition: "brasileirao", season: 2019 },
    });
    const data = JSON.parse(textOf(res));
    assert.ok(data.table.length >= 16);
    assert.equal(data.table[0].rank, 1);
  });

  test('Scenario: tool call "dataset_info" reports all six files loaded', async () => {
    const res = await client.callTool({ name: "dataset_info", arguments: {} });
    const data = JSON.parse(textOf(res));
    assert.equal(Object.keys(data.files).length, 6);
    assert.ok(data.totals.matches > 20000);
    assert.ok(data.totals.players > 15000);
  });

  test("Scenario: unknown tool returns an error, not a crash", async () => {
    // The SDK may either reject or return an isError result; either is fine
    // as long as the server stays alive.
    let crashed = false;
    try {
      const res = await client.callTool({ name: "no_such_tool", arguments: {} });
      if (res.isError !== true) crashed = true;
    } catch {
      /* expected rejection */
    }
    assert.ok(!crashed, "expected an error result for unknown tool");
    // Server still functional afterwards.
    const { tools } = await client.listTools();
    assert.ok(tools.length > 0);
  });
});

describe("Feature: Query performance", () => {
  before(() => {
    getEngine();
  });

  test("Scenario: simple lookups respond in < 2 seconds", () => {
    const engine = getEngine();
    const t0 = performance.now();
    engine.lastMeeting("Flamengo", "Corinthians");
    engine.findPlayers({ name: "Neymar", limit: 5 });
    engine.teamStats("Palmeiras", { season: 2023 });
    const elapsed = performance.now() - t0;
    assert.ok(elapsed < 2000, `simple lookups took ${elapsed.toFixed(0)}ms`);
  });

  test("Scenario: aggregate queries respond in < 5 seconds", () => {
    const engine = getEngine();
    const t0 = performance.now();
    engine.standings("brasileirao", 2019);
    engine.leagueAverages();
    engine.biggestWins(undefined, undefined, 10);
    engine.bestHomeRecord(10);
    const elapsed = performance.now() - t0;
    assert.ok(elapsed < 5000, `aggregate queries took ${elapsed.toFixed(0)}ms`);
  });
});