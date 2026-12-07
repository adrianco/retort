# Flow

```mermaid
sequenceDiagram
    Client->>server.c: {"method":"tools/call","params":{"name":"find_matches","arguments":{...}}}
    server.c->>queries.c: call_tool(db, "find_matches", args)
    queries.c->>queries.c: validate(tool, args)
    queries.c->>queries.c: make_filters(args) — team_key/normalize/iso_date
    queries.c->>sqlite: prepare + bind named params, step rows
    sqlite-->>queries.c: result rows
    queries.c->>queries.c: page(rows) — total/returned/offset/limit/next_offset
    queries.c-->>server.c: cJSON result
    server.c-->>Client: {"result":{"content":[{"type":"text","text":"<json>"}],"isError":false}}
```

On startup `main` calls `load_data("data/kaggle")`, which opens an in-memory SQLite DB, imports the five match CSVs and the FIFA CSV, then builds a deduplicated `matches` table by linking overlapping fixtures across sources. The stdio loop reads one JSON message per line, `handle_line` parses it (supporting JSON-RPC batches), and `dispatch` routes by method. A `tools/call` is validated against the tool's JSON schema, user strings are canonicalized (accent folding, team aliases, date parsing), and only constant SQL fragments are interpolated — all user values use named bindings, so the queries are injection-safe. Results are paginated and returned as serialized JSON text inside the MCP `content` envelope. Notable: no input validation is skipped (explicit `validate` + `make_filters` gate every call), errors are returned as structured JSON-RPC errors or `isError:true` tool results rather than crashing, and the server exits non-zero if it cannot serialize a reply or hits a stdin error.
