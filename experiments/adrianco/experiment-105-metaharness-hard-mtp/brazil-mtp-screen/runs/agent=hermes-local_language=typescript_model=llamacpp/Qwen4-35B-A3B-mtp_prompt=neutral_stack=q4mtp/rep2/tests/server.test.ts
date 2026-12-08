/**
 * MCP server integration tests: full client↔server handshake over the
 * in-memory transport, exercising tool listing/invocation, resources and
 * prompts (spec: MCP server connected to an LLM for query processing).
 */

import { beforeAll, afterAll, describe, expect, it } from 'vitest';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import type { CallToolResult } from '@modelcontextprotocol/sdk/types.js';
import { createServer } from '../src/server.js';
import type { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';

let server: McpServer;
let client: Client;

function textOf(result: unknown): string {
  const r = result as Record<string, unknown>;
  if (Array.isArray(r.contents)) {
    const first = r.contents[0] as { text?: string };
    return first.text ?? '';
  }
  if (Array.isArray(r.messages)) {
    const msg = r.messages[0] as { content?: { text?: string } };
    return msg.content?.text ?? '';
  }
  const blocks = r.content as Array<{ text?: string }> | undefined;
  return blocks?.[0]?.text ?? '';
}

beforeAll(async () => {
  server = createServer();
  const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair();
  client = new Client({ name: 'test-client', version: '1.0.0' });
  await Promise.all([server.connect(serverTransport), client.connect(clientTransport)]);
}, 30_000);

afterAll(async () => {
  await client.close();
  await server.close();
});

describe('Feature: MCP surface', () => {
  it('Scenario: the server exposes the full tool set', async () => {
    const { tools } = await client.listTools();
    const names = tools.map((t) => t.name);
    for (const expected of [
      'search_matches', 'head_to_head', 'team_stats', 'competitions_for_team',
      'standings', 'team_rankings', 'league_stats', 'biggest_wins', 'venue_records',
      'search_players', 'club_player_summary', 'find_derbies', 'dataset_info', 'answer_question',
    ]) {
      expect(names, expected).toContain(expected);
    }
    // Every tool carries a description for the LLM.
    for (const t of tools) {
      expect(t.description?.length ?? 0, t.name).toBeGreaterThan(10);
    }
  });

  it('Scenario: the server exposes dataset/competition/team resources', async () => {
    const { resources } = await client.listResources();
    const uris = resources.map((r) => r.uri);
    expect(uris).toContain('soccer://datasets');
    expect(uris).toContain('soccer://competitions');
    expect(uris).toContain('soccer://teams');
  });

  it('Scenario: the server exposes analysis prompts', async () => {
    const { prompts } = await client.listPrompts();
    const names = prompts.map((p) => p.name);
    expect(names).toContain('season_review');
    expect(names).toContain('head_to_head_report');
    expect(names).toContain('player_report');
  });
});

describe('Feature: Tool invocation over MCP', () => {
  it('Scenario: answer_question answers a natural-language question', async () => {
    const t0 = Date.now();
    const result = (await client.callTool({ name: 'answer_question', arguments: { question: 'Who won the 2019 Brasileirao?' } })) as CallToolResult;
    expect(Date.now() - t0).toBeLessThan(2000); // spec: simple lookups < 2s
    expect(result.isError).toBeFalsy();
    const text = textOf(result);
    expect(text).toContain('Flamengo');
    expect(text).toContain('routed via: standings');
  });

  it('Scenario: head_to_head returns the rivalry record', async () => {
    const result = (await client.callTool({ name: 'head_to_head', arguments: { teamA: 'Flamengo', teamB: 'Fluminense' } })) as CallToolResult;
    expect(result.isError).toBeFalsy();
    const text = textOf(result);
    expect(text).toContain('Flamengo vs Fluminense');
    expect(text).toContain('head-to-head');
  });

  it('Scenario: search_players finds Brazilian players', async () => {
    const result = (await client.callTool({ name: 'search_players', arguments: { nationality: 'Brazil', limit: 3 } })) as CallToolResult;
    expect(result.isError).toBeFalsy();
    const text = textOf(result);
    expect(text).toContain('Neymar');
    expect(text).toContain('827');
  });

  it('Scenario: standings computes the 2019 table', async () => {
    const result = (await client.callTool({ name: 'standings', arguments: { season: 2019 } })) as CallToolResult;
    expect(result.isError).toBeFalsy();
    const text = textOf(result);
    expect(text).toContain('Flamengo');
    expect(text).toContain('90 pts');
  });

  it('Scenario: an unknown competition is rejected with a helpful error', async () => {
    const result = (await client.callTool({ name: 'search_matches', arguments: { competition: 'Quidditch League', team: 'Flamengo' } })) as CallToolResult;
    expect(result.isError).toBe(true);
    expect(textOf(result)).toContain('Unknown competition');
  });

  it('Scenario: an unknown team is rejected with a helpful error', async () => {
    const result = (await client.callTool({ name: 'head_to_head', arguments: { teamA: 'Flamengo', teamB: 'Nowhere FC' } })) as CallToolResult;
    expect(result.isError).toBe(true);
  });

  it('Scenario: schema validation rejects wrong types', async () => {
    const result = (await client.callTool({ name: 'standings', arguments: { season: 'not-a-number' } })) as CallToolResult;
    expect(result.isError).toBe(true);
    expect(textOf(result)).toContain('validation');
  });
});

describe('Feature: Resource and prompt reads', () => {
  it('Scenario: soccer://datasets returns parseable JSON with all six files', async () => {
    const result = (await client.readResource({ uri: 'soccer://datasets' }));
    const parsed = JSON.parse(textOf(result));
    expect(parsed.files).toHaveLength(6);
    expect(parsed.totals.matches).toBeGreaterThan(16000);
  });

  it('Scenario: soccer://competitions lists the five competitions', async () => {
    const result = (await client.readResource({ uri: 'soccer://competitions' }));
    const parsed = JSON.parse(textOf(result));
    expect(parsed).toHaveLength(5);
    expect(parsed.map((c: { id: string }) => c.id)).toContain('copa-libertadores');
  });

  it('Scenario: soccer://teams lists teams with match counts', async () => {
    const result = (await client.readResource({ uri: 'soccer://teams' }));
    const parsed = JSON.parse(textOf(result));
    expect(parsed.length).toBeGreaterThan(400);
    const flamengo = parsed.find((t: { key: string }) => t.key === 'flamengo');
    expect(flamengo.matches).toBeGreaterThan(100);
  });

  it('Scenario: the season_review prompt renders with arguments', async () => {
    const result = (await client.getPrompt({ name: 'season_review', arguments: { season: '2019' } }));
    const text = textOf(result);
    expect(text).toContain('2019');
    expect(text).toContain('standings');
  });

  it('Scenario: the head_to_head_report prompt renders with arguments', async () => {
    const result = (await client.getPrompt({ name: 'head_to_head_report', arguments: { teamA: 'Palmeiras', teamB: 'Santos' } }));
    const text = textOf(result);
    expect(text).toContain('Palmeiras');
    expect(text).toContain('Santos');
  });
});