# Flow

```mermaid
sequenceDiagram
    Client->>core.clj: launch (--data-dir)
    core.clj->>loader.clj: load-all(data-dir)
    loader.clj-->>core.clj: {matches, players, sources}
    core.clj->>mcp.clj: run-stdio!(db)
    Client->>mcp.clj: {"method":"tools/call","params":{"name":"head_to_head","arguments":{"a":"Flamengo","b":"Fluminense"}}}
    mcp.clj->>query.clj: head-to-head(db, a, b)
    query.clj->>normalize.clj: team-key(a), team-key(b)
    normalize.clj-->>query.clj: canonical keys
    query.clj-->>mcp.clj: {a-wins, b-wins, draws, matches}
    mcp.clj-->>Client: {"result":{"content":[{"type":"text","text":"{...json...}"}]}}
```

At startup `core.clj:-main` loads the six CSVs via `loader.clj:load-all`, normalizing every team name to a canonical key and parsing dates/ints, then enters a stdio read loop (`mcp.clj:run-stdio!`) reading one JSON-RPC message per line. A `tools/call` is dispatched by `handle-request` to `call-tool`, which maps tool arguments to a `query.clj` function; the result is serialized (LocalDate → string) and wrapped as MCP text content. Head-to-head counts home wins (`hg>ag`) plus away wins (`ag>hg`) for each team so the record is symmetric under argument swap — the bug the repair task fixed. Errors inside a tool are caught and returned as `{:error msg}`; unknown methods return JSON-RPC `-32601`. No external API calls, no network, no persistence — everything is in-memory over the provided datasets.
