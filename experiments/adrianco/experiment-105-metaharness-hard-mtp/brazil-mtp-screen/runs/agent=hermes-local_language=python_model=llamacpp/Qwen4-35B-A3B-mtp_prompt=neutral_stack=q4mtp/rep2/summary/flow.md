# Flow

```mermaid
sequenceDiagram
    Client->>server.py: tools/call {name:"standings", season:"2019"}
    server.py->>mcp.py: handle_message(request)
    mcp.py->>server.py: _tool_standings(store, args)
    server.py->>queries.py: standings(store, "2019", "brasileirao")
    queries.py->>loader.py: store.matches (deduped corpus)
    loader.py-->>queries.py: [Match]
    queries.py-->>server.py: {table, champion, points}
    server.py-->>mcp.py: text content payload
    mcp.py-->>Client: 200 {jsonrpc result}
```

A client sends a JSON-RPC `tools/call` over stdio. `mcp.Server.handle_message`
validates the envelope, dispatches to the registered `_tool_standings` handler,
which calls `queries.standings`. Standings are computed on the fly from the
deduplicated match corpus in `DataStore` (not hardcoded), then serialized back
as an MCP text-content result.

Notable characteristics: stdlib-only (no external deps, no MCP SDK — a
hand-rolled JSON-RPC server). The two Brasileirão CSVs describe overlapping
matches for 2012–2019, so `loader` deduplicates (keeps the historical file only
pre-2012) to avoid double-counting; the extended BR-Football dataset is opt-in.
Missing-data cases are handled gracefully (unlicensed players return
suggestions; relegation/top-scorers absent from data are labeled as inferred or
stated explicitly rather than failing).
