# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: {"method":"tools/call","params":{"name":"soccer","arguments":{"mode":"standings","season":2019,"competition":"Serie A"}}}
    main.rs->>rpc: dispatch by method
    rpc->>tool(): validate args against inputSchema
    rpc->>Db::query: args
    Db::query->>Db.games: filter by cup/season/dates/team
    Db::query->>Stats: accumulate W/D/L + goals per team
    Db::query-->>rpc: {summary, groups, records[]} JSON
    rpc-->>Client: {"result":{"content":[{"type":"text","text":"<json>"}]}}
```

A `tools/call` request is dispatched by `rpc()`, which first validates every argument against
the tool's `inputSchema` (enum membership, type, integer min/max) and rejects with `-32602` on
any mismatch. Valid calls reach `Db::query`, which filters the pre-merged `games` vector by the
supplied criteria, aggregates per-team `Stats` (points = 3·wins + draws), ranks by points → wins
→ goal difference → goals-for, paginates, and returns a JSON object serialized into the MCP
`content` text field. Data is loaded once at startup (`Db::load()`), so queries are in-memory.
Notable: single tool with a `mode` discriminator rather than one tool per capability; match
dedup across overlapping CSVs is done at load time; no external API calls.
