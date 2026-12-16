// retort-develop.mjs end to end with a stub attempt command (no retort run, no model calls).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const BRIDGE = join(dirname(fileURLToPath(import.meta.url)), '..', 'bin', 'retort-develop.mjs');

// Passes go on haiku@low, lean on opus@low; fails everything else. Echoes the seed it got.
const STUB = `
const a = process.argv;
const stage = a[a.indexOf('--stage') + 1];
const rung = JSON.parse(a[a.indexOf('--rung-json') + 1]);
const seed = a.includes('--seed-from') ? a[a.indexOf('--seed-from') + 1] : null;
const repairOf = a.includes('--repair-of-json') ? JSON.parse(a[a.indexOf('--repair-of-json') + 1]) : null;
const feedback = a.includes('--feedback-json') ? JSON.parse(a[a.indexOf('--feedback-json') + 1]) : [];
const win = (stage === 'go' && rung.id === 'claude-code:haiku@low') || (stage === 'lean' && rung.id === 'claude-code:opus@low');
console.log('noise line');
console.log(JSON.stringify({ success: win, score: win ? 1 : 0.5, diagnosis: win ? 'met' : 'unmet R34 missing on ' + rung.id, cost: rung.cost,
  result: '/runs/' + stage + '/' + rung.id,
  retort: { status: 'completed', seed, repair_of: repairOf && repairOf.rung.id, feedback: feedback.map((f) => f.diagnosis), duration_s: 60 } }));
`;

function plan(dir) {
  const rung = (agent, model, effort, cost) => ({ id: `${agent}:${model}${effort ? '@' + effort : ''}`, agent, model, effort, cost });
  const ladder = [rung('hermes-local', 'coder', undefined, 0), rung('claude-code', 'haiku', 'low', 1),
    rung('claude-code', 'opus', 'low', 9)];
  writeFileSync(join(dir, 'stub.mjs'), STUB);
  return {
    task: 'plaus', memory: join(dir, 'sim.json'), budget: 30,
    scope: { ownerId: 'o', repoId: 'r', benchmarkId: 'b', harnessVersion: '1' },
    policy: { similarStart: true, skipAfterFailures: 1 },
    priors: [{ problemKey: 'crud:go', rungId: ladder[0].id, success: true, score: 1, diagnosis: 'optimal.json local route', evidenceIds: [] }],
    stages: [
      { name: 'go', language: 'go', problemKey: 'plaus:go', requirements: ['R23'], ladder },
      { name: 'lean', language: 'lean', problemKey: 'plaus:lean', requirements: ['R34'], ladder, dependsOn: 'go', seed: 'best-failed' },
    ],
    attempt_cmd: [process.execPath, join(dir, 'stub.mjs')],
  };
}

function runBridge(dir, p, extra = []) {
  writeFileSync(join(dir, 'plan.json'), JSON.stringify(p));
  return spawnSync(process.execPath, [BRIDGE, '--plan', join(dir, 'plan.json'), '--out', join(dir, 'develop.json'), ...extra], { encoding: 'utf8' });
}

test('develop climbs, hands off, remembers, and the next plan starts at the winners', () => {
  const dir = mkdtempSync(join(tmpdir(), 'retort-develop-'));
  const p = { ...plan(dir), repair: false };
  const r = runBridge(dir, p);
  assert.equal(r.status, 0, r.stderr);
  const rec = JSON.parse(readFileSync(join(dir, 'develop.json'), 'utf8'));
  const [go, lean] = rec.stages;
  // go started on the prior's local rung (similar problem crud:go), then haiku@low passed
  assert.deepEqual(go.attempts.map((a) => a.rung.id), ['hermes-local:coder', 'claude-code:haiku@low']);
  assert.equal(go.winner.id, 'claude-code:haiku@low');
  // lean had no prior: cold climb; every attempt continued from go's winning work
  assert.deepEqual(lean.attempts.map((a) => a.rung.id), ['hermes-local:coder', 'claude-code:haiku@low', 'claude-code:opus@low']);
  assert.ok(lean.attempts.every((a) => a.retort.seed === '/runs/go/claude-code:haiku@low'));
  assert.equal(rec.termination, 'success');
  assert.equal(rec.plan_before.go.start, 'similar-success');
  assert.equal(rec.plan_after.lean.start, 'known-success');
  assert.equal(rec.plan_after.lean.order[0], 'claude-code:opus@low');
  assert.deepEqual(rec.plan_after.lean.skipped.map((s) => s.reason), ['below-known-success', 'below-known-success']);

  // priors are not seeded twice
  const again = runBridge(dir, p, ['--dry-run']);
  assert.match(again.stdout, /0 optimal.json prior\(s\) added/);
});

test('each attempt gets the earlier failures, and repairs the best failed attempt (ADR-327 decision 5)', () => {
  const dir = mkdtempSync(join(tmpdir(), 'retort-develop-'));
  const p = plan(dir);   // repair defaults on
  const r = runBridge(dir, p);
  assert.equal(r.status, 0, r.stderr);
  const rec = JSON.parse(readFileSync(join(dir, 'develop.json'), 'utf8'));
  const lean = rec.stages[1];
  const [a0, a1, a2] = lean.attempts.map((a) => a.retort);
  // first attempt: nothing failed yet, so it continues from go's winner with no notes
  assert.equal(a0.seed, '/runs/go/claude-code:haiku@low');
  assert.equal(a0.repair_of, null);
  assert.deepEqual(a0.feedback, []);
  // next attempts repair the best failed attempt so far and are told why earlier ones failed
  assert.equal(a1.repair_of, 'hermes-local:coder');
  assert.deepEqual(a1.feedback, ['unmet R34 missing on hermes-local:coder']);
  assert.deepEqual(a2.feedback, ['unmet R34 missing on claude-code:haiku@low', 'unmet R34 missing on hermes-local:coder']);
  assert.equal(rec.repair, true);
  assert.equal(rec.feedback_limit, 5);
});

test('a stage with seedFrom starts from that build; a repair then takes over', () => {
  const dir = mkdtempSync(join(tmpdir(), 'retort-develop-'));
  const p = plan(dir);
  p.stages = [{ ...p.stages[1], dependsOn: undefined, seed: undefined, seedFrom: '/archive/rust-winner' }];
  const r = runBridge(dir, p);
  assert.equal(r.status, 0, r.stderr);
  const [a0, a1] = JSON.parse(readFileSync(join(dir, 'develop.json'), 'utf8')).stages[0].attempts.map((a) => a.retort);
  assert.equal(a0.seed, '/archive/rust-winner');
  assert.equal(a1.seed, null);
  assert.equal(a1.repair_of, 'hermes-local:coder');
});
