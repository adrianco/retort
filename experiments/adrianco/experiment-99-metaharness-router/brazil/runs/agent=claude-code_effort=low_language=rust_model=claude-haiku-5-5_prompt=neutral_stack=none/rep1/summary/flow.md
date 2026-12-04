# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: start (--data-dir)
    main.rs->>data.rs: Dataset::load_dir()
    data.rs->>data.rs: parse 5 match CSVs + fifa_data.csv, dedupe fixtures
    data.rs-->>main.rs: Dataset (matches, players)
    Client->>mcp.rs: tools/call {name:"search_matches", arguments:{team:"Flamengo", opponent:"Fluminense"}}
    mcp.rs->>tools.rs: tools::call(ds, name, args)
    tools.rs->>tools.rs: validate args (opt_text/opt_date/opt_limit)
    tools.rs->>query.rs: find_matches(ds, MatchFilter)
    query.rs->>data.rs: resolve_team("Flamengo"), resolve_team("Fluminense")
    query.rs-->>tools.rs: Vec<&Match> newest-first
    tools.rs-->>mcp.rs: rendered text
    mcp.rs-->>Client: {result:{content:[{type:"text",text}], isError:false}}
```

The server loads all six CSVs once at startup (`main.rs` → `Dataset::load_dir`), merging the
five match files and de-duplicating fixtures that recur across overlapping sources (same
teams/score within one day). It then reads newline-delimited JSON-RPC messages on stdin. A
`tools/call` request is dispatched by name in `tools.rs`, where arguments are validated at the
boundary (type-checked, dates parsed, limits bounded) before calling the matching pure function
in `query.rs`. Team names are normalised through `teams::parse_team` (strip state suffix, fold
accents, apply aliases, disambiguate shared bases like "Atlético"/"América") so queries match
across the datasets' varied spellings. Results are rendered to human-readable text and returned
as MCP text content. Tool-level failures (bad input, no data) are reported as `isError:true`
results per the MCP spec; only malformed JSON or unknown methods/tools become JSON-RPC errors.

Notable: queries are fully in-memory and pure (deterministic, sub-millisecond); input validation
is thorough with argument-named error messages; standings and statistics are computed from match
results rather than hardcoded. No persistence layer, no async, no external network calls.
