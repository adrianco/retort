# Flow

```mermaid
sequenceDiagram
    Client->>main.go: {"method":"tools/call","params":{"name":"search_matches",...}}
    main.go->>call(): dispatch by tool name
    call()->>SearchMatches(): filter(args) → MatchFilter
    SearchMatches()->>Database.Matches: linear scan + normalized team match
    Database.Matches-->>SearchMatches(): []Match (sorted desc by date, limited)
    SearchMatches()-->>call(): results
    call()-->>main.go: {"content":[{"type":"text","text":"<json>"}]}
    main.go-->>Client: JSON-RPC response
```

On startup `main()` calls `LoadDatabase(dir)`, which reads all six CSVs under
`data/kaggle/` into in-memory `[]Match` / `[]Player` slices, then enters a
line-oriented stdin scan loop. Each request is dispatched by `call()` to one of six
query functions. Queries are O(n) linear scans over the in-memory slices (no index),
with team names normalized (accent/suffix stripping) via `norm`/`teamMatch`. Results
are JSON-marshaled into MCP `content` text.

Deviations worth noting: no pagination on `tools/list`; tool `inputSchema` is a bare
`{"type":"object"}` (argument names are not declared in the schema); errors on unknown
tools return `isError:true` but load failures `os.Exit(1)` the whole server; the
`BR-Football-Dataset.csv` rows derive `season` from the parsed date year since that file
has no season column.
