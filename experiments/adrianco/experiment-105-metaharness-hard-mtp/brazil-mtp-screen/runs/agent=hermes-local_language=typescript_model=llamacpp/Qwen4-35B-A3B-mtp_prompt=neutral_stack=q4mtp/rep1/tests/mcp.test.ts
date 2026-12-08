/**
 * End-to-end MCP protocol test: spawns the built server over stdio and
 * speaks real JSON-RPC to it — initialize, tools/list, tools/call, and an
 * invalid-arguments case.
 */

import { after, before, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const SERVER = path.join(ROOT, 'dist', 'server.js');

interface JsonRpcMessage {
  jsonrpc: string;
  id?: number | string;
  method?: string;
  params?: Record<string, unknown>;
  result?: Record<string, unknown>;
  error?: { code: number; message: string };
}

describe('MCP server (end-to-end over stdio)', () => {
  let child: ReturnType<typeof spawn>;
  let stdin: NodeJS.WritableStream;
  let stdout: NodeJS.ReadableStream;
  let buffer = '';
  const pending: JsonRpcMessage[] = [];
  const waiters: Array<{ predicate: (m: JsonRpcMessage) => boolean; resolve: (m: JsonRpcMessage) => void }> = [];
  let nextId = 1;

  before(async () => {
    child = spawn(process.execPath, [SERVER], {
      cwd: ROOT,
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    stdin = child.stdin as NodeJS.WritableStream;
    stdout = child.stdout as NodeJS.ReadableStream;
    const stderr = child.stderr as NodeJS.ReadableStream;
    (stdout as NodeJS.ReadStream).setEncoding('utf8');
    (stdout as NodeJS.ReadStream).on('data', (chunk: string) => {
      buffer += chunk;
      let idx: number;
      while ((idx = buffer.indexOf('\n')) !== -1) {
        const line = buffer.slice(0, idx).trim();
        buffer = buffer.slice(idx + 1);
        if (line === '') continue;
        const msg = JSON.parse(line) as JsonRpcMessage;
        const waiter = waiters.find((w) => w.predicate(msg));
        if (waiter) {
          waiters.splice(waiters.indexOf(waiter), 1);
          waiter.resolve(msg);
        } else {
          pending.push(msg);
        }
      }
    });
    // Drain stderr so the child never blocks on a full pipe.
    (stderr as NodeJS.ReadStream).setEncoding('utf8');
    stderr.on('data', () => {});
  });

  after(() => {
    child?.kill();
  });

  function send(msg: JsonRpcMessage): void {
    stdin.write(JSON.stringify(msg) + '\n');
  }

  function request(method: string, params: Record<string, unknown>, timeoutMs = 20000): Promise<JsonRpcMessage> {
    const id = nextId++;
    const pred = (m: JsonRpcMessage) => m.id === id;
    const existing = pending.find(pred);
    if (existing) {
      pending.splice(pending.indexOf(existing), 1);
      return Promise.resolve(existing);
    }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}`)), timeoutMs);
      waiters.push({
        predicate: pred,
        resolve: (m) => {
          clearTimeout(timer);
          resolve(m);
        },
      });
      send({ jsonrpc: '2.0', id, method, params });
    });
  }

  it('completes the MCP initialize handshake', { timeout: 30000 }, async () => {
    const res = await request('initialize', {
      protocolVersion: '2024-11-05',
      capabilities: {},
      clientInfo: { name: 'mcp-test', version: '1.0.0' },
    });
    assert.equal(res.error, undefined);
    const result = res.result as { protocolVersion: string; capabilities: Record<string, unknown>; serverInfo: { name: string } };
    assert.ok(result.protocolVersion);
    assert.ok(result.capabilities.tools, 'server must advertise tool capabilities');
    assert.equal(result.serverInfo.name, 'brazilian-soccer-mcp');
    send({ jsonrpc: '2.0', method: 'notifications/initialized' });
  });

  it('lists all 13 registered tools', async () => {
    const res = await request('tools/list', {});
    const tools = (res.result as { tools: Array<{ name: string; description?: string; inputSchema?: unknown }> }).tools;
    assert.equal(tools.length, 13);
    const names = tools.map((t) => t.name);
    for (const expected of [
      'search_matches', 'head_to_head', 'team_stats', 'team_competitions',
      'standings', 'relegations', 'dataset_stats', 'team_rankings',
      'search_players', 'player_details', 'player_stats', 'list_derbies', 'list_data_sources',
    ]) {
      assert.ok(names.includes(expected), `missing tool: ${expected}`);
    }
    for (const t of tools) {
      assert.ok((t.description ?? '').length > 10, `tool ${t.name} lacks a description`);
      assert.ok(t.inputSchema, `tool ${t.name} lacks an input schema`);
    }
  });

  it('tools/call head_to_head returns the Flamengo-Fluminense record', async () => {
    const res = await request('tools/call', {
      name: 'head_to_head',
      arguments: { team_a: 'Flamengo', team_b: 'Fluminense' },
    });
    assert.equal(res.error, undefined);
    const result = res.result as { content: Array<{ type: string; text: string }>; isError?: boolean };
    assert.notEqual(result.isError, true);
    const text = result.content.map((c) => c.text).join('\n');
    assert.match(text, /Flamengo/);
    assert.match(text, /Fluminense/);
    assert.match(text, /44/); // total matches in the dataset
  });

  it('tools/call standings returns the 2019 table', async () => {
    const res = await request('tools/call', {
      name: 'standings',
      arguments: { season: 2019 },
    });
    const result = res.result as { content: Array<{ type: string; text: string }>; isError?: boolean };
    assert.notEqual(result.isError, true);
    const text = result.content.map((c) => c.text).join('\n');
    assert.match(text, /Flamengo/);
    assert.match(text, /90/);
    assert.match(text, /Champion/i);
  });

  it('tools/call search_players finds Neymar', async () => {
    const res = await request('tools/call', {
      name: 'search_players',
      arguments: { name: 'Neymar', limit: 3 },
    });
    const result = res.result as { content: Array<{ type: string; text: string }>; isError?: boolean };
    assert.notEqual(result.isError, true);
    const text = result.content.map((c) => c.text).join('\n');
    assert.match(text, /Neymar Jr/);
  });

  it('tools/call with invalid arguments is rejected, not crashed', async () => {
    const res = await request('tools/call', {
      name: 'team_rankings',
      arguments: { metric: 'not_a_real_metric' },
    });
    // Either a JSON-RPC error or a tool-level error result is acceptable;
    // what must NOT happen is the server dying or hanging.
    const isError = res.error !== undefined || (res.result as { isError?: boolean } | undefined)?.isError === true;
    assert.ok(isError, 'invalid metric must produce an error');
  });

  it('server is still alive after the error case', async () => {
    const res = await request('tools/call', {
      name: 'list_data_sources',
      arguments: {},
    });
    const result = res.result as { content: Array<{ type: string; text: string }>; isError?: boolean };
    assert.notEqual(result.isError, true);
    const text = result.content.map((c) => c.text).join('\n');
    assert.match(text, /Brasileirao/i);
  });
});