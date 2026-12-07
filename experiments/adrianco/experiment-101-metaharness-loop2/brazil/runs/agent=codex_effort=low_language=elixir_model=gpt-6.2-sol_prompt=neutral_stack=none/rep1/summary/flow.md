# Flow

```mermaid
sequenceDiagram
    Client->>mcp.ex: {"method":"tools/call","name":"team_record","arguments":{...}}
    mcp.ex->>mcp.ex: handle_line/2 (JSON.decode) → handle/2 → dispatch/3
    mcp.ex->>mcp.ex: find tool schema, validate/2 args
    mcp.ex->>query.ex: Query.call(data, "team_record", args)
    query.ex->>query.ex: filtered/2 (normalize team, apply filters)
    query.ex->>query.ex: record/2 (fold W/L/D + goals), breakdown/3
    query.ex-->>mcp.ex: result map
    mcp.ex-->>Client: {result:{content:[text JSON], structuredContent: result}}
```

A `tools/call` request is JSON-decoded by `handle_line/2`; `handle/2` enforces the JSON-RPC 2.0 envelope (requiring a string/integer `id`, else returning an error or, for id-less notifications, nil). `dispatch/3` looks up the named tool's `inputSchema`, runs `validate/2` (required keys, per-type checks, date parsing, and cross-field rules like distinct team/opponent and team-required-for-venue), then calls `Query.call/3`. The query layer normalizes the team name through `Data.team/1`, filters the pre-merged fixture list, and folds a win/loss/draw + goals record, returning both a text JSON blob and `structuredContent`.

Notable: data is loaded once at startup (`Data.load/1`) into an in-memory structure, so every query is a pure in-process fold — no DB. The load step does non-trivial cross-file fixture dedup/merge (`merge_group/1`, `same_fixture?/2`, `combine/2`) to count a match appearing in three CSVs exactly once. Argument validation is explicit and hand-rolled (no JSON-schema library). Errors are returned as structured JSON-RPC errors, not exceptions.
