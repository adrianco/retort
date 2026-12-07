// retort-route: train @metaharness/router on retort's published optimal.json.
//
// retort (https://github.com/adrianco/retort) measures whole coding stacks (model x
// effort x agent x serving layer) on benchmark tasks in 13 languages, and publishes
// optimal.json: for every (task, language) the cheapest cloud and local stack measured
// to pass at the bar, with its pass-proportion, replicate count and mean USD per run.
//
// This package turns that feed into metaharness's own training format
// (`metaharness-routing-dataset@1`, the shape `Router.fromExamples` consumes) and asks
// the real `@metaharness/router` which stack to use. The routing decision is always
// metaharness's: nothing here re-implements it.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { readFile } from 'node:fs/promises';
import { Router } from '@metaharness/router';

/** The exact @metaharness/router version making the decisions (its exports hide package.json). */
export const ROUTER_VERSION = JSON.parse(readFileSync(
  new URL('../package.json', import.meta.resolve('@metaharness/router')), 'utf8')).version;

export const DEFAULT_FEED_URL =
  'https://raw.githubusercontent.com/adrianco/retort/main/optimal.json';
export const DATASET_SCHEMA = 'metaharness-routing-dataset@1';

/** Load ONE optimal.json from a URL or a local path. */
export async function loadFeed(source = DEFAULT_FEED_URL) {
  let text;
  if (/^https?:\/\//.test(source)) {
    const res = await fetch(source);
    if (!res.ok) throw new Error(`fetching ${source}: HTTP ${res.status}`);
    text = await res.text();
  } else {
    text = await readFile(source, 'utf8');
  }
  const feed = JSON.parse(text);
  if (!feed || typeof feed.routes !== 'object') {
    throw new Error(`${source} has no "routes": not a retort optimal.json`);
  }
  // Provenance travels with every answer: which feed, generated when, from how many runs.
  feed._source = {
    source,
    sha256: createHash('sha256').update(text).digest('hex'),
    generated_at: feed.generated_at ?? null,
    master_db_runs: feed.master_db_runs ?? null,
  };
  return feed;
}

/**
 * Where the feed comes from when the caller names none. A LOCAL optimal.json wins: one
 * generated on your own machine describes what YOUR local models can do, and the
 * benchmarks YOU run, which the published feed cannot. Order:
 *   1. $RETORT_OPTIMAL_JSON (a path or URL)
 *   2. optimal.json in cwd or any parent, stopping at the repo root (a dir with .git)
 *   3. retort's published feed (DEFAULT_FEED_URL)
 */
export function discoverFeed({ cwd = process.cwd(), env = process.env } = {}) {
  if (env.RETORT_OPTIMAL_JSON) return env.RETORT_OPTIMAL_JSON;
  let dir = resolve(cwd);
  for (;;) {
    const candidate = join(dir, 'optimal.json');
    if (existsSync(candidate)) return candidate;
    if (existsSync(join(dir, '.git'))) break;      // never look above the repo
    const parent = dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return DEFAULT_FEED_URL;
}

/**
 * Load one or more feeds and merge them. With several, every route entry of every feed
 * becomes a candidate for its cell, so a local feed (your Hermes models, your own
 * benchmarks) and the published one (frontier models on retort's benchmarks) route
 * together. On a conflict -- the SAME stack@effort in the same cell -- the EARLIER feed
 * wins, so list the local one first. `sources` empty/undefined -> discoverFeed().
 */
export async function loadFeeds(sources, opts) {
  const list = (sources && sources.length) ? sources : [discoverFeed(opts)];
  const feeds = [];
  for (const src of list) feeds.push(await loadFeed(src === 'published' ? DEFAULT_FEED_URL : src));
  if (feeds.length === 1) return feeds[0];
  const routes = {};
  for (const f of feeds) {
    for (const [task, cells] of Object.entries(f.routes)) {
      routes[task] ??= {};
      for (const [lang, cell] of Object.entries(cells ?? {})) {
        const merged = (routes[task][lang] ??= { entries: [] });
        for (const [kind, rec] of entries(cell)) {
          if (!merged.entries.some(([, r]) => candidateId(r) === candidateId(rec))) {
            merged.entries.push([kind, rec]);
          }
        }
      }
    }
  }
  return { routes, _source: feeds.map((f) => f._source), generated_at: null, master_db_runs: null };
}

/** Tasks the feed has routes for. */
export function tasks(feed) {
  return Object.keys(feed.routes);
}

/** (kind, record) pairs of one routes cell; tolerates the older flat shape. */
function entries(cell) {
  if (!cell) return [];
  if (Array.isArray(cell.entries)) return cell.entries;          // a merged cell
  // A feed that lists EVERY qualifying stack (optimal.json >= 2026-12-07) gives the router
  // real alternatives; older feeds only carry the cheapest cloud and local entry.
  if (Array.isArray(cell.candidates) && cell.candidates.length) {
    return cell.candidates.map((r) => [r.kind || 'cloud', r]);
  }
  if ('cloud' in cell || 'local' in cell) {
    return ['local', 'cloud'].filter((k) => cell[k]).map((k) => [k, cell[k]]);
  }
  return [['cloud', cell]];
}

export function candidateId(rec) {
  return `${rec.stack}@${rec.effort || 'default'}`;
}

/**
 * optimal.json -> metaharness-routing-dataset@1 for one task.
 *
 * - one row per language; embedding = one-hot over `features` (named dims, so a
 *   consumer builds its query by name, never by index)
 * - candidates = every (stack, effort) the feed routes some language of the task to
 * - scores[c] = that cell's pass-proportion where c IS the cell's route, else an explicit 0.
 *   The feed lists only stacks that cleared the bar, so "not listed" = "not shown to
 *   qualify". The zero must be explicit: fromExamples drops a model from any row it has
 *   no score in, and k-NN would then borrow another language's result.
 * - prices[c] = mean USD/run over the cells c is routed in (local stacks are $0 in the
 *   feed). Router takes ONE price per model, hence one dataset per task.
 */
/**
 * Candidate filters, both opt-in (defaults keep the plain cheapest-qualifying behaviour):
 * - minN: a candidate measured fewer than minN times in a cell is not trusted there. exp-101: the
 *   router sent three hard cells to a $0 local model on ONE passing run each; one timed out.
 * - maxMinutes: a candidate whose mean wall-clock in the cell exceeds the budget is dropped, so
 *   "cheapest" cannot mean "free but three hours".
 */
function admitted(rec, { minN = 1, maxMinutes } = {}) {
  if ((rec.n ?? 0) < minN) return false;
  if (maxMinutes != null && rec.minutes != null && rec.minutes > maxMinutes) return false;
  return true;
}

export function toRoutingDataset(feed, task, { languages, kinds = ['local', 'cloud'], minN = 1, maxMinutes } = {}) {
  const routes = feed.routes[task];
  if (!routes) throw new Error(`optimal.json has no routes for task "${task}" (has: ${tasks(feed).join(', ')})`);
  const langs = languages ?? Object.keys(routes).sort();
  const candidates = {};
  const evidence = {};          // language -> candidate -> {n, pass, cost}
  for (const lang of langs) {
    evidence[lang] = {};
    for (const [kind, rec] of entries(routes[lang])) {
      if (!kinds.includes(kind)) continue;
      if (!admitted(rec, { minN, maxMinutes })) continue;
      const id = candidateId(rec);
      candidates[id] ??= { stack: rec.stack, models: rec.models ?? [], effort: rec.effort || 'default', kind };
      evidence[lang][id] = { n: rec.n ?? null, pass: rec.pass ?? null, cost: rec.cost ?? null,
                             minutes: rec.minutes ?? null };
    }
  }
  const prices = {};
  for (const id of Object.keys(candidates)) {
    const costs = langs.map((l) => evidence[l][id]?.cost).filter((c) => typeof c === 'number');
    prices[id] = costs.reduce((a, b) => a + b, 0) / costs.length;
  }
  const features = langs.map((l) => `lang:${l}`);
  const rows = langs.map((lang, i) => ({
    id: lang,
    embedding: features.map((_, j) => (i === j ? 1 : 0)),
    scores: Object.fromEntries(Object.keys(candidates).map((id) => [id, evidence[lang][id]?.pass ?? 0])),
    evidence: evidence[lang],
  }));
  return {
    schema: DATASET_SCHEMA,
    description: `retort optimal.json -> per-language routing set for task "${task}": `
      + 'score = measured pass-proportion (1.0 = every run fully passed); price = mean USD/run.',
    task,
    embeddingModel: 'one-hot(language)',
    dims: features.length,
    features,
    prices,
    models: Object.keys(candidates),
    candidates,
    rows,
    source: feed._source ?? null,
  };
}

/** Query vector for a language, built by feature name. */
export function embed(dataset, language) {
  const name = `lang:${language}`;
  if (!dataset.features.includes(name)) {
    throw new Error(`no measurements for language "${language}" on task "${dataset.task}" `
      + `(have: ${dataset.features.map((f) => f.slice(5)).join(', ')})`);
  }
  return dataset.features.map((f) => (f === name ? 1 : 0));
}

/** A metaharness Router trained on the dataset (k=1: the language's own cell decides). */
export function buildRouter(dataset, { k = 1, qualityBar = 1.0 } = {}) {
  return Router.fromExamples(dataset.rows, dataset.prices, { k, qualityBar });
}

/**
 * Route one language of the dataset's task. Returns the pick, every candidate's
 * prediction (cheapest first) and the evidence behind it.
 */
export function routeLanguage(dataset, language, { k = 1, qualityBar = 1.0, router } = {}) {
  router ??= buildRouter(dataset, { k, qualityBar });
  const q = embed(dataset, language);
  const pick = router.route(q);
  const row = dataset.rows.find((r) => r.id === language);
  const considered = dataset.models
    .map((id) => ({
      id,
      cost: dataset.prices[id],
      predictedQuality: router.predict(
        { id, costPerMTok: dataset.prices[id],
          examples: dataset.rows.map((r) => ({ embedding: r.embedding, quality: r.scores[id] })) },
        q),
      evidence: row.evidence[id] ?? null,
    }))
    .sort((a, b) => a.cost - b.cost);
  const c = dataset.candidates[pick.id];
  return {
    task: dataset.task,
    language,
    candidate: pick.id,
    stack: c.stack,
    models: c.models,
    model: c.models[0] ?? null,
    effort: c.effort,
    kind: c.kind,
    predictedQuality: pick.predictedQuality,
    metBar: pick.metBar,
    cost: pick.costPerMTok,
    evidence: row.evidence[pick.id] ?? null,
    considered,
  };
}

/** Route every language of a task (or the given ones), plus the receipt header. */
export function routeTask(feed, task, { languages, k = 1, qualityBar = 1.0, kinds, minN = 1, maxMinutes } = {}) {
  // Always train on the WHOLE task: prices are means over every routed cell, so a
  // subset would make one language's route depend on which others were asked about.
  const dataset = toRoutingDataset(feed, task, { kinds, minN, maxMinutes });
  const router = buildRouter(dataset, { k, qualityBar });
  const wanted = languages?.length ? languages : dataset.rows.map((r) => r.id);
  return {
    task,
    router: { package: '@metaharness/router', version: ROUTER_VERSION, k, qualityBar, minN,
              maxMinutes: maxMinutes ?? null },
    trained_on: dataset.source,
    routes: wanted.map((lang) => routeLanguage(dataset, lang, { router })),
  };
}
