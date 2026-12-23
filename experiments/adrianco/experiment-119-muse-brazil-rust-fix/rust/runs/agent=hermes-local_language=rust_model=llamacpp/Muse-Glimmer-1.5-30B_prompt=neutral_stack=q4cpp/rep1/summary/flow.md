# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: {"method":"tools/call","params":{"name":"head_to_head","arguments":{"team_a":"Flamengo","team_b":"Fluminense"}}}
    main.rs->>main.rs: handle() dispatches on method
    main.rs->>main.rs: call_tool("head_to_head", args)
    main.rs->>Store: head_to_head("Flamengo","Fluminense",...)
    Store->>Store: search_matches() → filter_matches() (team_matches via canonical_team)
    Store-->>main.rs: {count, team_a_wins, team_b_wins, draws, matches[]}
    main.rs-->>Client: {"result":{"content":[{text}],"structuredContent":{...}}}
```

At startup `main()` loads `data/kaggle/` once into an in-memory `Store` (CSV parse → team-name normalisation → cross-file de-duplication on `(season, canonical home, canonical away, score)` with a ±2-day date tolerance for the timezone-shifted `BR-Football-Dataset.csv`). Each stdin line is parsed as a JSON-RPC request; `handle()` routes `initialize`/`ping`/`tools/list`/`tools/call`. A `tools/call` looks up the named tool in `call_tool`, which calls the matching `Store` query, and returns both a human-readable `content` text block and a `structuredContent` JSON payload. Id-less requests and `notifications/*` produce no response; unknown methods return `-32601`. There is no network access and no external LLM — the `ask` tool routes natural-language phrasings heuristically (keyword matching on "standings"/"biggest"/"average goals"/" vs "/"player") rather than via a model.
