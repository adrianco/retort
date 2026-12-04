/**
 * Feature: MCP server tools, exercised end-to-end through an in-memory MCP client.
 */
import { describe, it, expect, beforeAll, afterAll } from "vitest";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { createServer } from "../../src/server.js";
import { matches, players } from "../fixtures/data.js";
import type { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";

describe("Feature: MCP tools", () => {
  let server: McpServer;
  let client: Client;

  beforeAll(async () => {
    server = createServer({ matches, players });
    client = new Client({ name: "test-client", version: "0.0.0" });
    const [a, b] = InMemoryTransport.createLinkedPair();
    await server.connect(a);
    await client.connect(b);
  });

  afterAll(async () => {
    await client.close();
    await server.close();
  });

  const call = async (name: string, args: Record<string, unknown>) => {
    const res = await client.callTool({ name, arguments: args });
    const first = (res.content as { type: string; text: string }[])[0];
    return first.text;
  };

  it("Scenario: all seven tools are advertised", async () => {
    const { tools } = await client.listTools();
    expect(tools.map((t) => t.name).sort()).toEqual([
      "club_summary", "find_matches", "head_to_head", "match_stats",
      "search_players", "standings", "team_record",
    ]);
  });

  it("Scenario: find_matches returns formatted match lines", async () => {
    const text = await call("find_matches", { team: "Flamengo", opponent: "Fluminense" });
    expect(text).toContain("3 match(es) found");
    expect(text).toContain("2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Série A)");
  });

  it("Scenario: team_record answers 'Corinthians home record in 2022'", async () => {
    const text = await call("team_record", { team: "Corinthians", season: 2022, venue: "home" });
    expect(text).toContain("Matches: 3");
    expect(text).toContain("Win rate: 66.7%");
  });

  it("Scenario: head_to_head reports the two-team record", async () => {
    const text = await call("head_to_head", { team_a: "Palmeiras", team_b: "Santos" });
    expect(text).toContain("Palmeiras 1 wins, Santos 0 wins, 0 draws");
  });

  it("Scenario: standings and match_stats return tables and aggregates", async () => {
    expect(await call("standings", { season: 2022 })).toContain("1. Corinthians - 10 pts");
    expect(await call("match_stats", { competition: "Copa Libertadores" })).toContain("Average goals per match: 8");
  });

  it("Scenario: search_players filters by position group and nationality", async () => {
    const text = await call("search_players", { nationality: "Brazil", position_group: "forward" });
    expect(text).toContain("Gabriel Barbosa");
    expect(text).toContain("Neymar Jr");
    expect(text).not.toContain("Lucas Paqueta");
  });

  it("Scenario: invalid input is rejected at the boundary", async () => {
    const res = await client.callTool({ name: "find_matches", arguments: { date_from: "01/02/2023" } });
    expect(res.isError).toBe(true);
  });

  it("Scenario: unknown team gives a clear message instead of an error", async () => {
    const text = await call("team_record", { team: "Nonexistent FC" });
    expect(text).toMatch(/No team matching/);
  });
});
