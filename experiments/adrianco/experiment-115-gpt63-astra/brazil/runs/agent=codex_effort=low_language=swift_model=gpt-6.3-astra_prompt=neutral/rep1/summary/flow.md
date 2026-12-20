# Flow

```mermaid
sequenceDiagram
    Host->>main.swift: {"method":"tools/call","params":{"name":"matches","arguments":{...}}}
    main.swift->>main.swift: validate args against tool inputSchema (enum/type)
    main.swift->>Graph: query("matches", args)
    Graph->>Graph: normalize team names, filter matches, sort, paginate
    Graph-->>main.swift: {total, offset, results:[...]}
    main.swift-->>Host: {"result":{"content":[{"type":"text","text":"<json>"}]}}
```

On startup the server constructs a `Graph` from the data directory (first CLI arg, default `data/kaggle`), parsing all six CSVs once with a hand-written UTF-8 CSV reader, normalizing team names (diacritic/case folding + alias and state-suffix handling), deduplicating overlapping Serie A results across sources, and sorting players by FIFA Overall. The read loop then consumes one JSON-RPC request per line from stdin. `tools/call` validates arguments against the tool's `inputSchema` (rejecting unknown keys / enum / type mismatches with -32602), dispatches to `Graph.query`, and wraps the JSON result as MCP text content. Notifications (no `id`) produce no response. Errors use standard JSON-RPC codes (-32700/-32601/-32602). There is no network access and no external SDK — the MCP envelope and protocol-version negotiation are hand-rolled.
