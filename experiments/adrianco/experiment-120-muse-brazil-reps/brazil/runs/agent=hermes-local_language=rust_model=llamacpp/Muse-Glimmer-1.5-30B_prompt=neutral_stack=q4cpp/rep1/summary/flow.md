# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: initialize (JSON-RPC)
    main.rs-->>Client: serverInfo + capabilities
    Client->>main.rs: tools/call {name:"standings", args:{competition,season}}
    main.rs->>lib.rs: Dataset::standings(comp, season)
    lib.rs->>lib.rs: filter matches by key+season, dedup_key()
    lib.rs->>lib.rs: accumulate W/D/L + goals per team, sort by points/GD
    lib.rs-->>main.rs: Vec<TeamStats>
    main.rs->>lib.rs: format_standings(...)
    main.rs-->>Client: result {content:[text], structuredContent:[rows]}
```

On startup `main()` loads `$DATA_DIR` (default `data/kaggle`) via `Dataset::load_dir`, parsing the six CSVs into unified `Match`/`Player` vectors with normalized team names and dates, then serves newline-delimited JSON-RPC on stdin/stdout. A `tools/call` is dispatched by `call_tool` to the matching `Dataset` query method; results are returned both as human-readable `text` content and as `structuredContent`. The `standings` path is representative: matches are filtered by competition key and season, deduplicated across overlapping source files via `dedup_key()`, aggregated into `TeamStats`, and sorted by points → wins → goal difference → goals-for → name. Notable: zero external crates (CSV and JSON parsers are hand-rolled); errors inside a tool are returned as MCP `isError` results rather than JSON-RPC protocol errors; `ask` adds a keyword-heuristic natural-language router over the spec's sample questions.
