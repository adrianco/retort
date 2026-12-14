# Plausibility development view

A static single-page app (TypeScript, no framework) that shows a recorded run:
topology of zones a, b and c, a signal timeline with injected ground truth, and a
scoreboard. The `plausibility-viz` server (in `plausibility-viz/`) serves this
directory and replays a run file over WebSocket (ADR 11).

## Run it

1. Produce a run with the simulator. It writes `<out>/<scenario>/` containing
   `expected.jsonl` (verdict records), `ground_truth.jsonl` and `score.json`:

   ```sh
   cargo run -p plausibility-sim -- --scenario scenarios/missing.toml --out /tmp/runs
   ```

2. Build the UI bundle (emits `viz/dist/*.js`). Either install TypeScript once,
   or use any `tsc` 5.x on the PATH:

   ```sh
   cd viz && npm install && npm run build
   ```

3. Start the server and replay the run:

   ```sh
   cargo run -p plausibility-viz -- --run /tmp/runs/missing/expected.jsonl --viz viz --port 8080
   ```

4. Open http://127.0.0.1:8080/ in a browser.

Options: `--delay-ms N` sets the pause between replayed events (default 10, use 0
for an immediate replay). The server binds 127.0.0.1 only.

When `--run` points at `expected.jsonl`, the server also reads the sibling
`ground_truth.jsonl` and sends the sibling `score.json` (if present) as a score
event after the records.

## Wire format

Each WebSocket text frame is one JSON object `{"kind": ..., "data": ...}`:

- `truth`: one injected hazard from `ground_truth.jsonl`;
- `record`: one verdict record from `expected.jsonl`;
- `score`: the contents of `score.json`, sent once;
- `end`: replay finished (`data` is null).

Replay restarts for every new WebSocket connection.

## Tests

```sh
cargo test -p plausibility-viz        # SHA-1, base64, handshake, frame encoding, paths
cd viz && npm test                    # compiles, then runs model.test.js with node --test
```

## Limits

- The topology's fraud gateway has no signal of its own; it shows the count of
  hazardous records in its zone.
- Filter-health events, the spike ladder and a self-contained HTML export are not
  implemented yet.
