# Flow

```mermaid
sequenceDiagram
    Client->>index.ts: spawn (stdio)
    index.ts->>store.ts: new DataStore().load()
    store.ts->>csv.ts: parseCsv(6 files)
    store.ts->>normalize.ts: normalizeTeamName / dedup keys
    store.ts-->>index.ts: indexed matches + players
    index.ts->>server.ts: createServer(store, engine)
    Client->>server.ts: tools/call find_matches {team:"Flamengo"}
    server.ts->>query.ts: engine.findMatches(filter)
    query.ts->>store.ts: getMatchesForTeam("Flamengo")
    store.ts-->>query.ts: Match[]
    query.ts-->>server.ts: filtered+sorted matches
    server.ts-->>Client: JSON text content
```

On startup `index.ts` builds a `DataStore` that synchronously parses all six Kaggle CSVs (~24k matches, ~18k players, ~250ms), maps each source file through its own mapper into unified `Match`/`Player` records, drops scoreless rows, deduplicates fixtures that overlap between the two Brasileirão files (keyed on competition/season/date/normalized teams/score), and builds team/competition/season indexes. The MCP server then serves 15 tools over stdio; a `tools/call` is dispatched to the matching `QueryEngine` method, which filters/aggregates in memory using the normalized-name matcher and returns JSON. Notable: all data is held in memory (no DB), loading is one-shot and synchronous, team-name matching is normalization + fuzzy containment rather than exact string equality, and standings/averages are computed from match results rather than stored.
