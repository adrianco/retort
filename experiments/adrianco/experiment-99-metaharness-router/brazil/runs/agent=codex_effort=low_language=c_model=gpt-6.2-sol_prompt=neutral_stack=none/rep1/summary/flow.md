# Flow

```mermaid
sequenceDiagram
    Client->>server.c: {"method":"tools/call","params":{"name":"search_matches","arguments":{...}}}
    server.c->>server.c: handle() validates JSON-RPC envelope
    server.c->>query.c: call_tool(db, "search_matches", args, &error)
    query.c->>query.c: validate() args against tool schema
    query.c->>query.c: competition_name() + parse_date() normalize inputs
    query.c->>query.c: match_query() builds WITH rivalries/matched SQL
    query.c->>SQLite: prepare + bind filters + step (limit+1 rows)
    SQLite-->>query.c: result rows
    query.c-->>server.c: Json {rows, offset, returned, next_offset}
    server.c-->>Client: {"result":{"content":[{text}],"structuredContent":{...},"isError":false}}
```

A `tools/call` request is read line-by-line from stdin and parsed with a strict, UTF-8-validating tokener (`server.c:main`). `handle()` validates the JSON-RPC 2.0 envelope (rejecting bad `jsonrpc`/`method`/`id` with `-32600`, dropping notifications), then dispatches `tools/call` to `invoke()` → `call_tool()`. `call_tool()` looks up the tool, runs `validate()` against the per-tool parameter schema (type + range + required checks), normalizes the competition name, venue, and date range, then builds parameterized SQL — a `WITH rivalries, matched AS (...)` prefix feeds tool-specific projections (match list, team aggregates, standings window functions, player filters, or coverage counts). Results are paginated by requesting `limit+1` rows and reporting `next_offset`. The server returns the payload both as an MCP text content item and as `structuredContent`, with `isError` reflecting query success. Notable: all SQL uses bound parameters (no string interpolation of user values); team names are normalized through an accent-folding + alias table so "Flamengo-RJ", "Flamengo", and full club names resolve to one key; overlapping source files are reconciled into a deduplicated `fixtures` table at load time.
