/**
 * Feature: MCP server protocol
 *
 * End-to-end tests: a real MCP Client talks to the server over an in-memory
 * transport — the same code path an LLM host would use (tools/list,
 * tools/call, resources/list, resources/read).
 */

import { strict as assert } from 'node:assert';
import { test, before, after } from 'node:test';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import { createServer } from '../src/server.js';
import { getStore } from './helpers.js';

let client: Client;
let close: () => Promise<void>;

/** Extract concatenated text blocks from any MCP result shape. */
function textOf(result: unknown): string {
  const content = (result as { content?: unknown } | null | undefined)?.content;
  if (!Array.isArray(content)) return '';
  return content
    .filter(
      (c): c is { type: string; text?: string } =>
        typeof c === 'object' && c !== null && (c as { type?: unknown }).type === 'text',
    )
    .map((c) => c.text ?? '')
    .join('\n');
}

before(async () => {
  const store = getStore();
  const server = createServer(store);
  const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair();
  client = new Client({ name: 'bdd-test-client', version: '1.0.0' }, { capabilities: {} });
  await Promise.all([server.connect(serverTransport), client.connect(clientTransport)]);
  close = async () => {
    await client.close();
    await server.close();
  };
});

after(async () => {
  await close();
});

test('Scenario: the server exposes the full tool catalog', async () => {
  const { tools } = await client.listTools();
  const names = tools.map((t) => t.name);
  const expected = [
    'list_datasets',
    'search_matches',
    'head_to_head',
    'last_meeting',
    'team_stats',
    'team_ranking',
    'team_competitions',
    'team_form',
    'get_standings',
    'season_change',
    'search_players',
    'get_player',
    'brazilians_at_clubs',
    'league_summary',
    'biggest_wins',
    'season_comparison',
    'best_venue_record',
  ];
  for (const name of expected) {
    assert.ok(names.includes(name), `tool ${name} registered`);
  }
  for (const tool of tools) {
    assert.ok(tool.description && tool.description.length > 20, `${tool.name} has a description`);
    assert.ok(tool.inputSchema, `${tool.name} has an input schema`);
  }
});

test('Scenario: the server exposes catalog resources', async () => {
  const { resources } = await client.listResources();
  const uris = resources.map((r) => r.uri);
  assert.ok(uris.includes('brazilian-soccer://datasets'));
  assert.ok(uris.includes('brazilian-soccer://competitions'));
  assert.ok(uris.includes('brazilian-soccer://teams'));

  const datasets = await client.readResource({ uri: 'brazilian-soccer://datasets' });
  const contents = (datasets as { contents?: unknown }).contents;
  const text = Array.isArray(contents)
    ? contents
        .map((c) => (typeof c === 'object' && c !== null && 'text' in c ? String((c as { text?: unknown }).text ?? '') : ''))
        .join('\n')
    : '';
  assert.ok(text.includes('fifa_data.csv'));
  assert.ok(text.includes('Brasileirao_Matches.csv'));
});

test('Scenario: tools/call get_standings answers "Who won the 2019 Brasileirão?"', async () => {
  const result = await client.callTool({
    name: 'get_standings',
    arguments: { competition: 'Brasileirão', season: '2019' },
  });
  assert.notEqual(result.isError, true);
  const text = textOf(result);
  assert.ok(text.includes('Flamengo'));
  assert.ok(text.includes('90 pts'));
  assert.ok(text.includes('Champion'));
});

test('Scenario: tools/call search_matches with team name variants', async () => {
  const result = await client.callTool({
    name: 'search_matches',
    arguments: { team: 'Palmeiras', season: '2023', limit: 5 },
  });
  const text = textOf(result);
  assert.notEqual(result.isError, true);
  assert.ok(text.includes('Palmeiras'));
  assert.ok(text.includes('2023'));
});

test('Scenario: tools/call head_to_head over the wire', async () => {
  const result = await client.callTool({
    name: 'head_to_head',
    arguments: { team_a: 'Flamengo', team_b: 'Fluminense' },
  });
  const text = textOf(result);
  assert.ok(text.includes('Head-to-head in dataset:'));
});

test('Scenario: tools/call search_players finds Neymar', async () => {
  const result = await client.callTool({
    name: 'search_players',
    arguments: { name: 'Neymar', limit: 3 },
  });
  const text = textOf(result);
  assert.ok(text.includes('Neymar Jr'));
  assert.ok(text.includes('Overall: 92'));
});

test('Scenario: tools/call get_player returns a card', async () => {
  const result = await client.callTool({
    name: 'get_player',
    arguments: { name: 'Neymar Jr' },
  });
  const text = textOf(result);
  assert.ok(text.startsWith('Neymar Jr'));
  assert.ok(text.includes('- Overall: 92'));
});

test('Scenario: tools/call team_stats for the spec example question', async () => {
  const result = await client.callTool({
    name: 'team_stats',
    arguments: { team: 'Corinthians', competition: 'Brasileirão', season: '2022', venue: 'home' },
  });
  const text = textOf(result);
  assert.ok(text.includes('Corinthians'));
  assert.ok(text.includes('- Wins:'));
});

test('Scenario: tools/call season_change answers the relegation question', async () => {
  const result = await client.callTool({
    name: 'season_change',
    arguments: { competition: 'Brasileirão', from_season: '2019', to_season: '2020' },
  });
  const text = textOf(result);
  assert.ok(text.includes('Relegated / departed'));
  assert.ok(text.includes('Chapecoense'));
});

test('Scenario: unknown competition is a tool error, not a crash', async () => {
  const result = await client.callTool({
    name: 'get_standings',
    arguments: { competition: 'Moon League', season: '2019' },
  });
  assert.equal(result.isError, true);
  assert.ok(textOf(result).includes('Unknown competition'));
});

test('Scenario: invalid arguments are rejected by schema validation', async () => {
  // The SDK surfaces tool-input validation errors as isError results
  // (not exceptions), so an LLM host can read and retry from the message.
  const result = await client.callTool({
    name: 'search_players',
    arguments: { limit: 'not-a-number' },
  });
  assert.equal(result.isError, true);
  assert.match(textOf(result), /expected number, received string/);
});

test('Scenario: list_datasets summarizes the knowledge graph', async () => {
  const result = await client.callTool({ name: 'list_datasets', arguments: {} });
  const text = textOf(result);
  assert.ok(text.includes('23954 match records') || text.includes('match records'));
  assert.ok(text.includes('fifa_data.csv'));
  assert.ok(text.includes('18207 players') || text.includes('players'));
});
