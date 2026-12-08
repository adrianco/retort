# Run Summary: brazilian-soccer-mcp (rust · claude-haiku-5-5 · effort=low)

## Surface

An MCP (Model Context Protocol) server, written in dependency-free Rust (std only),
that exposes natural-language-friendly queries over six Brazilian-soccer Kaggle
datasets (five match files + the FIFA player file). It speaks JSON-RPC 2.0 over
stdio and registers seven tools covering match search, team records, head-to-head,
computed league standings, aggregate statistics, venue rankings, and player search.

See `modules.md` for the module map and `interfaces.md` for the tool/RPC surface.

## Architecture at a glance

Layered, with a strict one-directional dependency flow:

```
main.rs ──► rpc.rs ──► tools.rs ──► query.rs ──► data.rs ──► {csv, date, team, json}
 (stdio)   (JSON-RPC)  (schemas +   (pure        (CSV load +   (std-only
            MCP methods) formatting)  aggregation) unify/dedup)  primitives)
```

- **Primitives** (`json`, `csv`, `date`, `team`): hand-written std-only parsers and
  a team-name normaliser (fold accents, strip state suffixes).
- **`data`**: loads the six CSVs into a unified `Match`/`Player` model, canonicalises
  competition names, and de-duplicates overlapping match rows across files.
- **`query`**: pure filtering + aggregation — `MatchFilter`, records (W/L/D, goals),
  standings, head-to-head, league stats, biggest wins, venue ranking, player search.
- **`tools`**: the MCP tool catalogue (schemas), argument validation, and plain-text
  response formatting.
- **`rpc`**: JSON-RPC 2.0 framing and MCP method dispatch (`initialize`, `tools/list`,
  `tools/call`, `ping`, notifications).

## Tests

48 tests total (24 unit across the primitive/data/query layers; 8 protocol-level in
`tests/protocol.rs`; 16 BDD-style in `tests/bdd_scenarios.rs` run against the real
`data/kaggle/` CSVs). No skipped or ignored tests.
