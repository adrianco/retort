#!/usr/bin/env node
// retort -> @metaharness/router bridge.
//
// The routing DECISION is made here, by metaharness's own Router (k-NN over
// labelled examples, cheapest candidate predicted to clear the quality bar).
// retort only supplies the labelled examples (measured pass-proportions from
// master.db) and executes whatever this returns. Keeping the decision in the
// real library -- not a Python re-implementation of it -- is the point: a routed
// experiment then measures metaharness, not our imitation of it.
//
// stdin:  {"routers": {<task>: {"k", "qualityBar", "candidates": [{id, costPerMTok, examples}]}},
//          "queries": [{"task", "language", "embedding"}]}
// stdout: {"router": {"package", "version"}, "routes": [{task, language, pick, predictions}]}
import { readFileSync } from 'node:fs';
import { Router } from '@metaharness/router';

// The package's `exports` map hides package.json, so read it by path. Recorded so
// every routed experiment names the exact router version that made its decisions.
const pkg = JSON.parse(readFileSync(
  new URL('./node_modules/@metaharness/router/package.json', import.meta.url), 'utf8'));

const problem = JSON.parse(readFileSync(0, 'utf8'));
const routers = {};
for (const [task, spec] of Object.entries(problem.routers ?? {})) {
  routers[task] = new Router({ k: spec.k, qualityBar: spec.qualityBar, candidates: spec.candidates });
}

const routes = (problem.queries ?? []).map((qy) => {
  const router = routers[qy.task];
  if (!router) throw new Error(`no router for task ${qy.task}`);
  const spec = problem.routers[qy.task];
  // Per-candidate predictions are the receipt: they show WHY the pick won, and
  // which cheaper candidates were considered and rejected.
  const predictions = spec.candidates.map((c) => ({
    id: c.id,
    cost: c.costPerMTok,
    predictedQuality: router.predict(c, qy.embedding),
  }));
  return { task: qy.task, language: qy.language, pick: router.route(qy.embedding), predictions };
});

process.stdout.write(JSON.stringify({
  router: { package: pkg.name, version: pkg.version },
  routes,
}));
