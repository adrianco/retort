#!/usr/bin/env node
// retort-route CLI. Pulls retort's optimal.json (default: the repo's main branch),
// trains @metaharness/router on it, and routes.
//
//   retort-route route   --task rest-api-crud [--language rust ...] [--cloud-only] [--json]
//   retort-route dataset --task rest-api-crud [--out file.json]   # metaharness-routing-dataset@1
//   retort-route tasks
//
// Common: --feed <url|path> (default DEFAULT_FEED_URL), --k <n> (1), --bar <q> (1.0)
import { writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { DEFAULT_FEED_URL, loadFeed, routeTask, tasks, toRoutingDataset } from '../src/index.mjs';

const USAGE = `usage: retort-route <route|dataset|tasks> [--task T] [--language L]... [--feed URL|PATH]
                    [--cloud-only] [--k N] [--bar Q] [--out FILE] [--json]
  feed default: ${DEFAULT_FEED_URL}`;

function fail(msg) {
  process.stderr.write(`retort-route: ${msg}\n${USAGE}\n`);
  process.exit(2);
}

const { values: o, positionals } = (() => {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        task: { type: 'string' }, language: { type: 'string', multiple: true },
        feed: { type: 'string', default: DEFAULT_FEED_URL }, k: { type: 'string', default: '1' },
        bar: { type: 'string', default: '1.0' }, out: { type: 'string' },
        'cloud-only': { type: 'boolean', default: false }, json: { type: 'boolean', default: false },
        help: { type: 'boolean', short: 'h', default: false },
      },
    });
  } catch (e) { return fail(e.message); }
})();

const cmd = positionals[0];
if (o.help || !cmd) { process.stdout.write(USAGE + '\n'); process.exit(o.help ? 0 : 2); }

const k = Number(o.k), qualityBar = Number(o.bar);
if (!Number.isInteger(k) || k < 1) fail('--k must be a positive integer');
if (!(qualityBar >= 0 && qualityBar <= 1)) fail('--bar must be in [0, 1]');
const kinds = o['cloud-only'] ? ['cloud'] : ['local', 'cloud'];

let feed;
try { feed = await loadFeed(o.feed); } catch (e) { fail(e.message); }

if (cmd === 'tasks') {
  process.stdout.write(tasks(feed).join('\n') + '\n');
} else if (cmd === 'dataset') {
  if (!o.task) fail('--task is required');
  const ds = toRoutingDataset(feed, o.task, { kinds });
  const text = JSON.stringify(ds, null, 1) + '\n';
  if (o.out) writeFileSync(o.out, text); else process.stdout.write(text);
} else if (cmd === 'route') {
  if (!o.task) fail('--task is required');
  let result;
  try { result = routeTask(feed, o.task, { languages: o.language, k, qualityBar, kinds }); }
  catch (e) { fail(e.message); }
  if (o.json) {
    process.stdout.write(JSON.stringify(result) + '\n');
  } else {
    const s = result.trained_on;
    process.stdout.write(`trained on ${s.source} (generated ${s.generated_at}, ${s.master_db_runs} runs) `
      + `with @metaharness/router ${result.router.version}, k=${k}, bar=${qualityBar}\n`);
    for (const r of result.routes) {
      const n = r.evidence?.n ?? '-';
      process.stdout.write(`${r.language.padEnd(11)} ${r.candidate.padEnd(52)} `
        + `q=${r.predictedQuality.toFixed(2)} n=${n} $${r.cost.toFixed(3)}/run`
        + `${r.metBar ? '' : '  NO STACK MEASURED TO CLEAR THE BAR'}\n`);
    }
  }
} else {
  fail(`unknown command "${cmd}"`);
}
