# retort-route

Route coding work to the **cheapest stack measured to pass it**.

[retort](https://github.com/adrianco/retort) benchmarks whole coding stacks (model × effort
level × agent × serving layer) on two tasks in 13 languages, and publishes
[`optimal.json`](https://github.com/adrianco/retort/blob/main/optimal.json): for every
(task, language), the cheapest cloud and local stack measured to pass, with its
pass-proportion, replicate count `n` and mean USD per run.

`retort-route` loads that file and trains ruvnet's
[`@metaharness/router`](https://www.npmjs.com/package/@metaharness/router) on it. The routing
decision is always the real `Router`'s; this package only translates the feed into
metaharness's own training format, `metaharness-routing-dataset@1`.

Not yet on npm. Until it is, install from a checkout (`npm pack` here, then
`npm i ./retort-route-0.1.0.tgz`) or run `node bin/retort-route.mjs`.

```bash
npx retort-route route --task rest-api-crud --language rust
npx retort-route route --task brazil-soccer-mcp --cloud-only --json
npx retort-route dataset --task rest-api-crud --out routing-dataset.json
npx retort-route tasks
```

```js
import { loadFeeds, routeTask, toRoutingDataset } from 'retort-route';

const feed = await loadFeeds();          // discovery; or loadFeeds(['./optimal.json', 'published'])
const { routes } = routeTask(feed, 'rest-api-crud', { languages: ['rust'], kinds: ['cloud'] });
// -> [{ language: 'rust', model: 'claude-haiku-5-5', effort: 'low', kind: 'cloud',
//       predictedQuality: 1, metBar: true, cost: 0.018, evidence: { n: 3, pass: 1, cost: 0.011 },
//       considered: [ ...every candidate, cheapest first ] }]

const ds = toRoutingDataset(feed, 'rest-api-crud');  // feed @metaharness/router yourself
```

## Which optimal.json: a local one first

A feed generated on **your** machine (run retort there, then `retort report optimal
--routing-json optimal.json`) describes what your local models can do and the benchmarks
you run, which the published feed cannot. So with no `--feed`, the feed is chosen like this:

1. `$RETORT_OPTIMAL_JSON` (path or URL)
2. `optimal.json` in the current directory or any parent, stopping at the repo root
3. retort's published feed (`main` branch)

Repeat `--feed` to **merge** feeds: every route entry of every feed becomes a candidate for
its cell, and the earlier feed wins a conflict (the same stack@effort in the same cell).
`published` names the published feed:

```bash
retort-route route --task rest-api-crud --feed ./optimal.json --feed published
retort-route tasks                     # includes any benchmark your local feed adds
```

Task names are whatever the feed's `routes` has, so your own benchmarks route the same way.

## How the feed becomes a training set

| dataset field | from optimal.json |
|---|---|
| `features` / `embedding` | one-hot over the task's languages, named `lang:<language>`. Build a query by name with `embed(ds, 'rust')`. |
| `models` | every (stack, effort) the feed routes some language of the task to, e.g. `Claude Haiku 5.5@low` |
| `rows[].scores[m]` | the cell's measured pass-proportion where `m` IS the cell's route, else an **explicit 0**: the feed lists only stacks that cleared the bar, so "not listed" means "not shown to qualify". |
| `prices[m]` | mean USD/run over the cells `m` is routed in (local stacks are $0). The router takes one price per model, so there is one dataset per task. |
| `rows[].evidence` | `{n, pass, cost}` per routed candidate, carried through so a caller can see how much evidence a pick rests on |

`k=1` and `qualityBar=1.0` by default: the language's own measured cell decides, and only a
stack that fully passed every measured run qualifies.

## Weigh evidence and time, not just dollars

A cost-only router sends work to a \$0 local model whenever one has passed, even once, even if it
took two hours. Two opt-in filters change that:

- `--min-n N` (`minN`): ignore a candidate measured fewer than N times in that cell.
- `--max-minutes M` (`maxMinutes`): ignore a candidate whose mean wall-clock in that cell is over M.

They need a feed that lists every qualifying candidate per cell (`routes.<task>.<lang>.candidates`,
retort's optimal.json since 2026-12-07); with an older feed they can only remove the single cheapest
entry. Measured on retort's routine benchmark: no filters, \$0.02 and 361 min; `--min-n 2
--max-minutes 30`, \$0.25 and 131 min; both 13/13.

## Read the answer honestly

- **`evidence.n`** — many cells are `n=1`. A 1.00 from one run is a point estimate with no
  error bar; prefer a better-replicated alternative (see `considered`) when costs are close.
- **`metBar: false`** — nothing measured clears the bar for that language. You get the
  best-predicted candidate, not a recommendation.
- **`kind: 'local'`** routes were measured on one 64 GB Apple-silicon machine with a specific
  local serving stack. Use `--cloud-only` unless you run the same stack.
- **Feature space.** This routes on (task class, language) only. Mapping your work onto those
  keys ("this change is routine CRUD in Rust") is the caller's job. Routing on a prompt's
  content would need text embeddings plus per-prompt outcomes, which retort does not produce.
- **Freshness.** Every answer carries `trained_on: {source, sha256, generated_at,
  master_db_runs}`. The feed only changes when retort regenerates it.

## Develop

```bash
npm ci && npm test        # node:test, no network
```
