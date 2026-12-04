# Flow

```mermaid
sequenceDiagram
    Client->>mcp.ex: {"method":"tools/call","params":{"name":"find_matches",...}}
    mcp.ex->>mcp.ex: JSON.decode + respond/2 (id present?)
    mcp.ex->>mcp.ex: dispatch "tools/call" -> lookup @tools
    mcp.ex->>mcp.ex: validate(args, required, fields)
    mcp.ex->>query.ex: Query.run(data, "find_matches", args)
    query.ex->>query.ex: matches(data, args) filter + page(items, args)
    query.ex-->>mcp.ex: %{total, offset, items, next_offset}
    mcp.ex-->>Client: {result:{structuredContent, content:[text]}}
```

A `tools/call` line arrives on stdin and is JSON-decoded in `mcp.ex:handle/2`. `respond/2` requires a string/integer `id` (notifications without one return nothing). `dispatch/3` looks the tool up in the `@tools` registry, then `validate/3` checks required args, per-field types, and cross-field rules (opponent requires team; date_from ≤ date_to) — an invalid call returns an in-band `{isError: true}` result rather than a protocol error. On success, `Query.run/3` filters the preloaded in-memory dataset and `page/2` slices the result; the handler wraps it as both `structuredContent` and a JSON text block. All data is loaded once at `main/1` startup from `data/kaggle` (overridable via `SOCCER_DATA_DIR`); queries are pure and read-only. Notable: no network or disk access per request, CSV parsing is hand-rolled with a regex field splitter, and fixtures are deduplicated/merged across overlapping source files before querying.
