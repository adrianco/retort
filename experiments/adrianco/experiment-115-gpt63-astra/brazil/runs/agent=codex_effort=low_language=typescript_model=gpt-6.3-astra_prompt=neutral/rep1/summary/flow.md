# Flow

```mermaid
sequenceDiagram
    Client->>server.ts: tools/call {name:"matches", arguments:{...}}
    server.ts->>server.ts: call() validates args vs inputSchema
    server.ts->>soccer.ts: searchMatches(q)
    soccer.ts->>soccer.ts: select(q) — normalize team/date, filter merged matches
    soccer.ts-->>server.ts: page(rows, q) → {total, results}
    server.ts-->>Client: {content:[{type:"text", text: JSON}]}
```

A `tools/call` request is parsed from a stdin line, dispatched in `call()` which looks up the
tool and validates every argument against its `inputSchema` (type, enum, min/max) before running.
`searchMatches` calls `select()` to normalize the team/date inputs and filter the merged match
set, then sorts and paginates. The result is serialized to a JSON text block per MCP convention.
Datasets are loaded once at module import (`read()` over six CSVs) and merged by an ordered
team-pair + season/date key; the extended feed fills missing scores. Argument validation errors
and unknown tools are returned as `{isError:true}` rather than thrown, so the loop stays alive.
