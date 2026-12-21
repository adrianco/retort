# Flow

```mermaid
sequenceDiagram
    Client->>mcp.go: tools/call {name:"team_stats", args}
    mcp.go->>mcp.go: handle() -> callTool()
    mcp.go->>queries.go: TeamStats(team, season, comp, ...)
    queries.go->>normalize.go: NormalizeTeam(team)
    normalize.go-->>queries.go: canonical key
    queries.go->>queries.go: iterate Store.Matches, aggregate W/D/L + goals
    queries.go-->>mcp.go: TeamStats struct
    mcp.go->>format.go: formatTeamStats(st)
    format.go-->>mcp.go: text
    mcp.go-->>Client: result {content:[text], structuredContent:st}
```

A `tools/call` request is decoded in `mcp.go:handle`, dispatched by `callTool` to the matching query in `queries.go`. Team names are canonicalized through `normalize.go:NormalizeTeam` (state-suffix stripping, accent folding, alias mapping, with Atlético-MG/-PR/-GO kept distinct) before matches are filtered or aggregated in a single pass over the in-memory `Store.Matches` slice. The result is rendered to text by `format.go` and returned alongside the structured object. Data is loaded once at startup by `LoadStore`; all six CSVs are read eagerly into memory and queries are linear scans (no index), which is adequate for the ~24k-match / ~18k-player dataset. The `ask` tool wraps this path with lightweight keyword intent extraction. Notable: no pagination index (linear scan per call), no concurrency guard (read-only after load, so safe), and missing data files are tolerated (recorded as count 0) rather than fatal.
