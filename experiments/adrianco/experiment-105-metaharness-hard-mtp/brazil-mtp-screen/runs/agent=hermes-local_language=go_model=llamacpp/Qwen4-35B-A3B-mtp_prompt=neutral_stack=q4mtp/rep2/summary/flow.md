# Flow

```mermaid
sequenceDiagram
    participant Client as LLM client (stdio)
    participant Server as mcpserver (tools.go)
    participant Engine as query.Engine
    participant Store as store.Store
    participant Fmt as format.go
    Client->>Server: call search_matches {team:"Flamengo", ...}
    Server->>Engine: SearchMatches(params)
    Engine->>Engine: ResolveTeam("Flamengo") → normalized keys
    Engine->>Store: MatchesForKey(key) → candidate IDs
    Store-->>Engine: []matchID
    Engine->>Engine: applyFilter (competition/season/date/round/rivalry)
    Engine->>Engine: sortMatchesDesc + MatchViewFor(id)
    Engine-->>Server: SearchMatchesResult
    Server->>Fmt: formatSearchMatches(result)
    Fmt-->>Server: human-readable text
    Server-->>Client: CallToolResult {text content + structured value}
```

At startup (`main.go`) the binary resolves the `data/kaggle` directory, then `store.NewStore` reads all six CSVs once, normalizing team names (`textutil.NormalizeTeam`) and dates (`textutil.ParseDate`) and building team/season/competition/source indexes in memory; `mcpserver.New` wraps a `query.Engine` over that store and registers the 15 tools before serving MCP over stdio.

A representative request — `search_matches` for a team — resolves the free-form team name to normalized keys (state-qualified keys preferred, with a base-prefix fallback), looks up candidate match IDs from the in-memory team index, applies the remaining filters, sorts most-recent-first, converts each hit to a `MatchView`, and renders it as MCP text. All queries run against pre-built in-memory indexes, so there is no per-query disk or network access.

Notable behaviors: matches with unparseable scores (`"NA"`/`"-"`) are kept and listed but marked `GoalsValid=false` and excluded from goal statistics; team-name matching is accent- and state-suffix-insensitive; when a team query matches nothing the engine returns similar-name suggestions instead of an error. The instructions string warns that top scorers cannot be computed (no goalscorer data) and that some Brazilian clubs have no FIFA player entries. Standings and cup champions are computed from match results rather than stored.
