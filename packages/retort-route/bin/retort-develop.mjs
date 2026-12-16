#!/usr/bin/env node
// retort-develop: @metaharness/router's develop() (ADR-326/327/328) as the driver of a
// retort development task. Written by `retort metaharness develop` (src/retort/metaharness_develop.py),
// which resolves develop.yaml into the plan this reads. Every attempt calls back into
// `retort metaharness attempt`, an ordinary gated, judged retort run. Every attempt, failures
// included, is remembered in Darwin's SimMemory.
//
//   retort-develop.mjs --plan develop.resolved.json --out develop.json [--dry-run]
//
// --dry-run: seed the memory's priors and print each stage's plan (rung order and skips),
// then stop. Nothing is run and nothing is recorded beyond the priors.
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { develop, planLadder, simExperience } from '@metaharness/router';
import { SimMemory } from '@metaharness/darwin';

const { values: o } = parseArgs({
  options: { plan: { type: 'string' }, out: { type: 'string' }, 'dry-run': { type: 'boolean', default: false } },
});
if (!o.plan || !o.out) {
  process.stderr.write('usage: retort-develop.mjs --plan develop.resolved.json --out develop.json [--dry-run]\n');
  process.exit(2);
}
const plan = JSON.parse(readFileSync(o.plan, 'utf8'));
const sim = new SimMemory(plan.memory);
const sim_memory = simExperience(sim, {
  scope: plan.scope,
  modelOf: (id) => id.replace(/^[^:]+:/, '').replace(/@[^@]*$/, ''),
});
// Problem keys are `<task>:<language>`. A SIMILAR problem is the same language in another task
// (rest-api-crud:go for plausibility-from-docs:go). SIM's lexical recall also matches on the
// shared task name, which would let the Go stage's winner set the Lean stage's start: a
// language this run has never tried would not climb cold. So the language must match.
const langOf = (key) => key.split(':').pop();
const memory = {
  async recall(key, hint) {
    const r = await sim_memory.recall(key, hint);
    return { exact: r.exact, similar: r.similar.filter((o) => langOf(o.problemKey) === langOf(key)) };
  },
  record: (o) => sim_memory.record(o),
};
const log = (s) => process.stdout.write(`${s}\n`);

// Seed optimal.json's routes once: a prior already in memory is not appended again.
async function seedPriors() {
  let added = 0;
  for (const p of plan.priors) {
    const { exact } = await memory.recall(p.problemKey);
    if (exact.some((x) => x.rungId === p.rungId && x.success)) continue;
    await memory.record({ ...p, at: new Date().toISOString(), delta: 0 });
    added++;
  }
  return added;
}

async function plans() {
  const out = {};
  for (const s of plan.stages) {
    const recall = await memory.recall(s.problemKey, s.language);
    const p = planLadder(s.ladder, recall, plan.policy);
    out[s.name] = {
      problemKey: s.problemKey, start: p.start, order: p.order.map((r) => r.id),
      skipped: p.skipped.map((x) => ({ rung: x.rung.id, reason: x.reason })),
      priors: p.priors.slice(0, 6).map((x) => ({ problemKey: x.problemKey, rung: x.rungId, success: x.success })),
    };
  }
  return out;
}

function printPlans(title, ps) {
  log(title);
  for (const [name, p] of Object.entries(ps)) {
    log(`  ${name} (${p.problemKey}): start=${p.start}`);
    log(`    order: ${p.order.join(' > ')}`);
    for (const k of p.skipped) log(`    skip ${k.rung}: ${k.reason}`);
  }
}

const stageByName = new Map(plan.stages.map((s) => [s.name, s]));
let attempts = 0;
const extra = [];   // retort detail per attempt, joined to the receipt by order

async function attempt(rung, ctx) {
  attempts++;
  const args = [...plan.attempt_cmd.slice(1), '--stage', ctx.stage, '--rung-json', JSON.stringify(rung),
    '--index', String(ctx.attemptIndex)];
  // ADR-327 decision 5: repair this climb's best failed attempt (never a crash: score 0),
  // else continue from the earlier stage's work.
  const bf = ctx.bestFailed;
  const start = ctx.prior ?? stageByName.get(ctx.stage)?.seedFrom;
  const repair = plan.repair !== false && bf && bf.result && bf.score > 0 ? bf : undefined;
  if (repair) {
    args.push('--repair-of-json', JSON.stringify({ rung: { id: repair.rung.id }, score: repair.score,
      diagnosis: repair.diagnosis, result: repair.result }));
  } else if (start) {
    args.push('--seed-from', start);
  }
  if (ctx.feedback?.length) args.push('--feedback-json', JSON.stringify(ctx.feedback));
  log(`[${new Date().toISOString()}] ${ctx.stage} a${ctx.attemptIndex}: ${rung.id}` +
      (repair ? ` (repairing ${repair.rung.id}, score ${repair.score.toFixed(2)})`
        : start ? ` (continuing ${start.split('/').slice(-4).join('/')})` : '') +
      (ctx.feedback?.length ? `, ${ctx.feedback.length} failure note(s)` : ''));
  const r = spawnSync(plan.attempt_cmd[0], args, { encoding: 'utf8', maxBuffer: 64 << 20 });
  const line = (r.stdout || '').trim().split('\n').pop() || '';
  let res;
  try { res = JSON.parse(line); } catch {
    throw new Error(`retort metaharness attempt exit ${r.status}: ${(r.stderr || line).slice(-400)}`);
  }
  if (res.harness_error) throw new Error(res.harness_error);
  extra.push({ stage: ctx.stage, rung: rung.id, ...res.retort });
  log(`    ${res.success ? 'MET ' : 'FAIL'} score ${res.score.toFixed(2)} $${res.cost.toFixed(2)} ` +
      `${((res.retort.duration_s || 0) / 60).toFixed(0)} min: ${res.diagnosis.slice(0, 200)}`);
  return res;
}

const started = new Date().toISOString();
const seeded = await seedPriors();
const before = await plans();
printPlans(`Memory ${plan.memory}: ${seeded} optimal.json prior(s) added. Plan:`, before);
if (o['dry-run']) {
  writeFileSync(o.out.replace(/\.json$/, '.dry-run.json'), JSON.stringify({ started, plan_before: before }, null, 1) + '\n');
  process.exit(0);
}

const receipt = await develop({
  stages: plan.stages.map((s) => ({
    name: s.name, problemKey: s.problemKey, ladder: s.ladder, seed: s.seed, dependsOn: s.dependsOn,
    maxAttempts: s.maxAttempts, maxCost: s.maxCost, hint: s.language,
  })),
  attempt, memory, policy: plan.policy, maxCost: plan.budget ?? undefined,
  feedbackLimit: plan.feedback_limit ?? 5,
});
const after = await plans();
printPlans('Next run would start:', after);

// Join retort detail onto the attempts (develop() records attempts in execution order).
let i = 0;
for (const st of receipt.stages) {
  if (st.skipped) continue;
  for (const a of st.attempts) {
    if (!a.error) a.retort = extra[i++];
  }
  st.language = stageByName.get(st.name).language;
  st.requirements = stageByName.get(st.name).requirements;
}
writeFileSync(o.out, JSON.stringify({
  started, finished: new Date().toISOString(), driver: '@metaharness/router develop() (ADR-326/327/328)',
  task: plan.task, optimal_json: plan.optimal_json, policy: plan.policy, budget: plan.budget,
  repair: plan.repair !== false, feedback_limit: plan.feedback_limit ?? 5,
  memory: plan.memory, priors_added: seeded, plan_before: before, plan_after: after,
  attempts, ...receipt,
}, null, 1) + '\n');
log(`develop: ${receipt.termination}, $${receipt.costSpent.toFixed(2)}, ${attempts} attempt(s). Receipt: ${o.out}`);
