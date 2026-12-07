import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { Router } from '@metaharness/router';
import { DATASET_SCHEMA, embed, loadFeed, routeTask, toRoutingDataset } from '../src/index.mjs';

const local = { stack: 'Local 80B', models: ['mlxlocal/m80'], effort: 'default', cost: 0, pass: 1, n: 3 };
const cloud = (stack, model, effort, cost, n = 3) => ({ stack, models: [model], effort, cost, pass: 1, n });
const FEED = {
  generated_at: '2026-12-04T00:00:00Z',
  master_db_runs: 10,
  routes: {
    'rest-api-crud': {
      python: { local, cloud: cloud('Cheap', 'claude-cheap', 'low', 0.01) },
      go: { local: null, cloud: cloud('Cheap', 'claude-cheap', 'low', 0.03) },
      rust: { local: null, cloud: cloud('Dear', 'gpt-dear', 'high', 0.5, 1) },
      cobol: null,
    },
  },
};

async function feed() {
  const p = join(mkdtempSync(join(tmpdir(), 'retort-route-')), 'optimal.json');
  writeFileSync(p, JSON.stringify(FEED));
  return loadFeed(p);
}

test('loadFeed records which feed it read', async () => {
  const f = await feed();
  assert.equal(f._source.generated_at, '2026-12-04T00:00:00Z');
  assert.equal(f._source.sha256.length, 64);
});

test('loadFeed refuses a file with no routes', async () => {
  const p = join(mkdtempSync(join(tmpdir(), 'retort-route-')), 'x.json');
  writeFileSync(p, '{}');
  await assert.rejects(loadFeed(p), /not a retort optimal.json/);
});

test('dataset is metaharness-routing-dataset@1 with explicit zeros and mean prices', async () => {
  const ds = toRoutingDataset(await feed(), 'rest-api-crud');
  assert.equal(ds.schema, DATASET_SCHEMA);
  assert.deepEqual(ds.features, ['lang:cobol', 'lang:go', 'lang:python', 'lang:rust']);
  assert.deepEqual(ds.models.sort(), ['Cheap@low', 'Dear@high', 'Local 80B@default']);
  for (const row of ds.rows) assert.equal(Object.keys(row.scores).length, 3);   // every model, every row
  const py = ds.rows.find((r) => r.id === 'python');
  assert.deepEqual(py.scores, { 'Local 80B@default': 1, 'Cheap@low': 1, 'Dear@high': 0 });
  assert.equal(ds.prices['Cheap@low'], 0.02);
  assert.equal(ds.prices['Local 80B@default'], 0);
  // fromExamples is the canonical consumer of the format
  assert.ok(Router.fromExamples(ds.rows, ds.prices, { k: 1, qualityBar: 1 }));
});

test('route: local where it clears, else cheapest cloud, model AND effort', async () => {
  const r = routeTask(await feed(), 'rest-api-crud');
  const picks = Object.fromEntries(r.routes.map((x) => [x.language, x.candidate]));
  assert.deepEqual(picks, {
    cobol: picks.cobol, go: 'Cheap@low', python: 'Local 80B@default', rust: 'Dear@high' });
  assert.equal(r.routes.find((x) => x.language === 'rust').effort, 'high');
  assert.equal(r.routes.find((x) => x.language === 'cobol').metBar, false);   // flagged, not hidden
  assert.match(r.router.version, /^\d+\.\d+\.\d+$/);
});

test('cloud-only drops local candidates', async () => {
  const r = routeTask(await feed(), 'rest-api-crud', { kinds: ['cloud'], languages: ['python'] });
  assert.equal(r.routes[0].candidate, 'Cheap@low');
});

test('a language subset does not change prices (routes never depend on what else was asked)', async () => {
  const f = await feed();
  const one = routeTask(f, 'rest-api-crud', { languages: ['python'], kinds: ['cloud'] });
  const all = routeTask(f, 'rest-api-crud', { kinds: ['cloud'] });
  assert.equal(one.routes[0].cost, all.routes.find((x) => x.language === 'python').cost);
});

test('unknown language is an error, not a guess', async () => {
  const ds = toRoutingDataset(await feed(), 'rest-api-crud');
  assert.throws(() => embed(ds, 'fortran'), /no measurements for language "fortran"/);
});

import { discoverFeed, loadFeeds, DEFAULT_FEED_URL } from '../src/index.mjs';
import { mkdirSync } from 'node:fs';

test('discovery: env, then optimal.json up to the repo root, then the published feed', () => {
  const root = mkdtempSync(join(tmpdir(), 'retort-route-repo-'));
  mkdirSync(join(root, '.git'));
  const deep = join(root, 'a', 'b');
  mkdirSync(deep, { recursive: true });
  assert.equal(discoverFeed({ cwd: deep, env: {} }), DEFAULT_FEED_URL);   // none: published
  writeFileSync(join(root, 'optimal.json'), '{}');
  assert.equal(discoverFeed({ cwd: deep, env: {} }), join(root, 'optimal.json'));   // local wins
  assert.equal(discoverFeed({ cwd: deep, env: { RETORT_OPTIMAL_JSON: '/x.json' } }), '/x.json');
});

test('discovery never looks above the repo root', () => {
  const outer = mkdtempSync(join(tmpdir(), 'retort-route-outer-'));
  writeFileSync(join(outer, 'optimal.json'), '{}');           // a stray file ABOVE the repo
  const repo = join(outer, 'repo');
  mkdirSync(join(repo, '.git'), { recursive: true });
  assert.equal(discoverFeed({ cwd: repo, env: {} }), DEFAULT_FEED_URL);
});

test('merged feeds: local Hermes + another benchmark + published frontier route together', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'retort-route-merge-'));
  const mine = {
    generated_at: 'local', master_db_runs: 4,
    routes: {
      'rest-api-crud': { go: { local: { ...local, stack: 'My Hermes 32B', models: ['mlxlocal/my32b'], n: 2 }, cloud: null } },
      'my-benchmark': { kotlin: { local: null, cloud: cloud('Cheap', 'claude-cheap', 'low', 0.05) } },
    },
  };
  writeFileSync(join(dir, 'mine.json'), JSON.stringify(mine));
  writeFileSync(join(dir, 'pub.json'), JSON.stringify(FEED));
  const f = await loadFeeds([join(dir, 'mine.json'), join(dir, 'pub.json')]);
  assert.equal(f._source.length, 2);
  assert.deepEqual(Object.keys(f.routes).sort(), ['my-benchmark', 'rest-api-crud']);   // your benchmark too
  const r = routeTask(f, 'rest-api-crud', { languages: ['go'] });
  // go: my local Hermes entry (from my feed) and the published cloud entry are both candidates; $0 local wins
  assert.ok(r.routes[0].considered.some((c) => c.id === 'My Hermes 32B@default'));
  assert.ok(r.routes[0].considered.some((c) => c.id === 'Cheap@low'));
  assert.equal(r.routes[0].kind, 'local');
  assert.equal(routeTask(f, 'my-benchmark').routes[0].candidate, 'Cheap@low');
});

const CAND_FEED = {
  generated_at: 'c', master_db_runs: 9,
  routes: { 'brazil-soccer-mcp': {
    python: { local: null, cloud: null, candidates: [
      { stack: 'Local Q4', models: ['llamacpp/q4'], effort: 'default', cost: 0, pass: 1, n: 1, minutes: 110, kind: 'local' },
      { stack: 'Haiku', models: ['claude-haiku'], effort: 'low', cost: 0.2, pass: 1, n: 4, minutes: 6, kind: 'cloud' },
    ] },
    go: { local: null, cloud: null, candidates: [
      { stack: 'Local Q4', models: ['llamacpp/q4'], effort: 'default', cost: 0, pass: 1, n: 3, minutes: 20, kind: 'local' },
      { stack: 'Haiku', models: ['claude-haiku'], effort: 'low', cost: 0.4, pass: 1, n: 4, minutes: 8, kind: 'cloud' },
    ] },
  } },
};

async function candFeed() {
  const p = join(mkdtempSync(join(tmpdir(), 'retort-route-cand-')), 'optimal.json');
  writeFileSync(p, JSON.stringify(CAND_FEED));
  return loadFeed(p);
}

test('every qualifying candidate is used when the feed lists them', async () => {
  const r = routeTask(await candFeed(), 'brazil-soccer-mcp');
  const picks = Object.fromEntries(r.routes.map((x) => [x.language, x.candidate]));
  assert.deepEqual(picks, { go: 'Local Q4@default', python: 'Local Q4@default' });   // $0 wins by default
});

test('minN: a one-run $0 route is not trusted (exp-101 python timed out on one)', async () => {
  const r = routeTask(await candFeed(), 'brazil-soccer-mcp', { minN: 2 });
  const picks = Object.fromEntries(r.routes.map((x) => [x.language, x.candidate]));
  assert.deepEqual(picks, { go: 'Local Q4@default', python: 'Haiku@low' });
  assert.equal(r.router.minN, 2);
});

test('maxMinutes: a free route slower than the budget is dropped', async () => {
  const r = routeTask(await candFeed(), 'brazil-soccer-mcp', { maxMinutes: 30 });
  const picks = Object.fromEntries(r.routes.map((x) => [x.language, x.candidate]));
  assert.deepEqual(picks, { go: 'Local Q4@default', python: 'Haiku@low' });
  const r2 = routeTask(await candFeed(), 'brazil-soccer-mcp', { maxMinutes: 10 });
  assert.ok(r2.routes.every((x) => x.candidate === 'Haiku@low'));
  assert.equal(r2.routes.find((x) => x.language === 'go').evidence.minutes, 8);
});
