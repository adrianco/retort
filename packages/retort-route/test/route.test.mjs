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
