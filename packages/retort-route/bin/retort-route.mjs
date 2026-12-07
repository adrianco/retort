#!/usr/bin/env node
// retort-route CLI. Loads optimal.json (a local one if present, else retort's published one),
// trains @metaharness/router on it, and routes.
//
//   retort-route route   --task rest-api-crud [--language rust ...] [--cloud-only] [--json]
//   retort-route dataset --task rest-api-crud [--out file.json]   # metaharness-routing-dataset@1
//   retort-route tasks
//
// Common: --feed <url|path|published> (repeatable; merged), --k <n> (1), --bar <q> (1.0)
import { writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { DEFAULT_FEED_URL, loadFeeds, routeTask, tasks, toRoutingDataset } from '../src/index.mjs';

const USAGE = `usage: retort-route <route|dataset|tasks> [--task T] [--language L]... [--feed URL|PATH|published]...
                    [--cloud-only] [--k N] [--bar Q] [--min-n N] [--max-minutes M] [--out FILE] [--json]
  feed: repeat --feed to merge feeds (earlier wins a conflict; 'published' = ${DEFAULT_FEED_URL}).
  With no --feed: $RETORT_OPTIMAL_JSON, else ./optimal.json up to the repo root, else the published feed.`;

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
        feed: { type: 'string', multiple: true }, k: { type: 'string', default: '1' },
        bar: { type: 'string', default: '1.0' }, out: { type: 'string' },
        'min-n': { type: 'string', default: '1' }, 'max-minutes': { type: 'string' },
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
const minN = Number(o['min-n']);
const maxMinutes = o['max-minutes'] != null ? Number(o['max-minutes']) : undefined;
if (!Number.isInteger(minN) || minN < 1) fail('--min-n must be a positive integer');
if (maxMinutes !== undefined && !(maxMinutes > 0)) fail('--max-minutes must be > 0');

let feed;
try { feed = await loadFeeds(o.feed); } catch (e) { fail(e.message); }

if (cmd === 'tasks') {
  process.stdout.write(tasks(feed).join('\n') + '\n');
} else if (cmd === 'dataset') {
  if (!o.task) fail('--task is required');
  const ds = toRoutingDataset(feed, o.task, { kinds, minN, maxMinutes });
  const text = JSON.stringify(ds, null, 1) + '\n';
  if (o.out) writeFileSync(o.out, text); else process.stdout.write(text);
} else if (cmd === 'route') {
  if (!o.task) fail('--task is required');
  let result;
  try { result = routeTask(feed, o.task, { languages: o.language, k, qualityBar, kinds, minN, maxMinutes }); }
  catch (e) { fail(e.message); }
  if (o.json) {
    process.stdout.write(JSON.stringify(result) + '\n');
  } else {
    const srcs = [].concat(result.trained_on);
    for (const s of srcs) {
      process.stdout.write(`trained on ${s.source} (generated ${s.generated_at}, ${s.master_db_runs} runs)\n`);
    }
    process.stdout.write(`with @metaharness/router ${result.router.version}, k=${k}, bar=${qualityBar}`
      + `, min-n=${minN}${maxMinutes ? `, max-minutes=${maxMinutes}` : ''}\n`);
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
