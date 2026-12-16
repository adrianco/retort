#!/usr/bin/env node
// Record one judged develop attempt into an AgentDB store, for the `feedback_via: agentdb`
// arm (exp-113). Agents get a READ-ONLY view of the same store (tooling level `agentdb`);
// this writer is the only thing that adds to it, so what an agent can pull is exactly the
// judge's verdicts, never another agent's notes.
//
//   echo '{"path":..., "session_id":..., "task":..., "reward":0.5, "success":false,
//          "critique":"..."}' | node agentdb-record.mjs
//
// Talks MCP over stdio to the same pinned agentdb the agents use, with the `learning`
// profile (reflexion_store is not in `readonly`). Prints the tool result as JSON.
import { spawn } from 'node:child_process';

export const AGENTDB_PACKAGE = 'agentdb@3.10.1';

export async function record(ep, { timeoutMs = 180000 } = {}) {
  for (const k of ['path', 'session_id', 'task', 'critique']) {
    if (!ep[k]) throw new Error(`agentdb-record: missing ${k}`);
  }
  const env = { ...process.env, AGENTDB_PATH: ep.path, AGENTDB_MCP_PROFILE: 'learning' };
  // detached: npx forks node, so kill the whole group or the server outlives us.
  const p = spawn('npx', ['-y', AGENTDB_PACKAGE, 'mcp', 'start'],
    { env, stdio: ['pipe', 'pipe', 'pipe'], detached: true });
  let buf = '';
  let err = '';
  const msgs = new Map();
  p.stdout.on('data', (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, i);
      buf = buf.slice(i + 1);
      try { const m = JSON.parse(line); if (m.id != null) msgs.set(m.id, m); } catch { /* log line */ }
    }
  });
  p.stderr.on('data', (d) => { err += d; });
  const send = (o) => p.stdin.write(JSON.stringify(o) + '\n');
  const wait = (id) => new Promise((res, rej) => {
    const t0 = Date.now();
    const iv = setInterval(() => {
      if (msgs.has(id)) { clearInterval(iv); res(msgs.get(id)); }
      else if (Date.now() - t0 > timeoutMs) {
        clearInterval(iv); rej(new Error(`agentdb timeout on ${id}: ${err.slice(-600)}`));
      }
    }, 50);
  });
  try {
    send({ jsonrpc: '2.0', id: 1, method: 'initialize',
      params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'retort-develop', version: '1' } } });
    await wait(1);
    send({ jsonrpc: '2.0', method: 'notifications/initialized' });
    send({ jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'reflexion_store', arguments: {
      session_id: ep.session_id, task: ep.task, critique: ep.critique,
      reward: Number(ep.reward ?? 0), success: Boolean(ep.success) } } });
    const r = await wait(2);
    if (r.error || r.result?.isError) throw new Error(`reflexion_store failed: ${JSON.stringify(r.error ?? r.result)}`);
    return r.result;
  } finally {
    try { process.kill(-p.pid, 'SIGTERM'); } catch { /* already gone */ }
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  let input = '';
  process.stdin.on('data', (d) => { input += d; });
  process.stdin.on('end', async () => {
    try {
      const out = await record(JSON.parse(input));
      process.stdout.write(JSON.stringify(out) + '\n');
      process.exit(0);
    } catch (e) {
      process.stderr.write(String(e?.stack ?? e) + '\n');
      process.exit(1);
    }
  });
}
