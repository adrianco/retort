# Flow

```mermaid
sequenceDiagram
    Client->>mcp.go: tools/call {name: "head_to_head", arguments}
    mcp.go->>mcp.go: handleRequest -> callTool
    mcp.go->>stats.go: HeadToHead(a, b, comp, season)
    stats.go->>data.go: SearchMatches(MatchQuery)
    data.go->>normalize.go: NormalizeTeam / teamMatches
    normalize.go-->>data.go: canonical keys
    data.go-->>stats.go: []Match (deduped, filtered)
    stats.go-->>mcp.go: HeadToHead{WinsA, WinsB, Draws, Results}
    mcp.go-->>Client: result {content:[text], structuredContent}
```

On startup `main` calls `LoadStore(dataDir)`, which parses the six CSVs into a unified `[]Match`/`[]Player` store, deduplicates fixtures reported by overlapping sources (same canonical teams/score/competition within a 2-day window, preferring the richer row), and sorts by date. The server then reads newline-delimited JSON-RPC from stdin. A `tools/call` is dispatched by `callTool` to the matching query function; team-name arguments are normalized (accent-folded, state-suffix-stripped, aliased) before filtering, and results are returned both as pretty-printed JSON text and as `structuredContent`. Notifications (null id) produce no response; unknown methods/tools return JSON-RPC errors (-32601 / -32602).

Notable: stdlib-only (no MCP SDK, no third-party deps — `go.mod` lists none); dedup is deliberate given overlapping source datasets; unscored rows (NA/-) are dropped at load so stats stay clean; team-name normalization is the dominant complexity, with explicit UF disambiguation for same-named clubs.
