# Flow

```mermaid
sequenceDiagram
    Client->>soccer.clj: {"method":"tools/call","params":{"name":"matches","arguments":{...}}}
    soccer.clj->>soccer.clj: respond — dispatch on method
    soccer.clj->>soccer.clj: call-tool — validate args vs inputSchema
    soccer.clj->>soccer.clj: query "matches" — select-games (filter @matches)
    soccer.clj->>matches (delay): force — read-table each CSV, build + combine sources
    matches (delay)-->>soccer.clj: vector of match maps (cached)
    soccer.clj->>soccer.clj: summary + record (standings) + page
    soccer.clj-->>Client: {"result":{"content":[{"type":"text","text":"<json>"}]}}
```

A `tools/call` request enters `-main`'s stdin loop, is parsed and routed by `respond`, and
`call-tool` validates each argument against the tool's `inputSchema` (type/enum/min/max) before
calling `query`. For `matches`, `select-games` filters the combined match collection — a
`delay` that lazily loads all CSVs on first touch, normalizes team names (`team`/`fold`/
`aliases`), de-duplicates overlapping sources via `combined`/`preferred?`, and backfills missing
scores with `scoreSource` attribution. Results are aggregated (`summary`, optional `record` from
`standings`) and paginated (`page`, capped at 100), then serialized to JSON text inside the MCP
`content` envelope. Notable: single-file design, no external services; argument validation and
JSON-RPC error handling are present; errors are caught and returned as `{:isError true}` rather
than thrown. Data loading is eager-per-process (first query pays full CSV parse cost).
