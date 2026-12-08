# Flow

```mermaid
sequenceDiagram
    Client->>server.ts: tools/call search_matches {team:"Flamengo", season:2019}
    server.ts->>server.ts: parseCompetition(args.competition)
    server.ts->>queries.ts: searchMatches(store, filter)
    queries.ts->>queries.ts: resolveTeam(store,"Flamengo") → canonical key
    queries.ts->>datastore: matchesByCompetition / matchesBySeason index
    datastore-->>queries.ts: candidate matches
    queries.ts->>queries.ts: filter by team/season/date, sort newest-first, slice to limit
    queries.ts-->>server.ts: {matches,totalMatched,returned,note}
    server.ts->>format.ts: formatMatchList(store,result)
    format.ts-->>server.ts: formatted text
    server.ts-->>Client: content[text] + ```json block
```

A tool call enters `server.ts`, which validates the Zod input schema, resolves any loose competition string to a `CompetitionId`, and delegates to the matching pure function in `queries.ts`. Queries operate entirely in memory over the `DataStore` built once at startup by `datastore.loadDataStore()` (which reads and de-dupes the six CSVs). The store exposes pre-built indexes (`matchesByTeam`, `matchesBySeason`, `matchesByCompetition`, `playersByNationality`), so a query selects the smallest candidate pool first, then applies remaining filters, sorts, and slices to the limit. Results are rendered by `format.ts` into human-readable text with a trailing fenced JSON block, and returned as MCP `content`. The `answer_question` tool adds an NL layer (`nlrouter.ts`) that classifies free text and dispatches to the same query functions.

Notable: input is validated via Zod at every tool boundary; unknown teams/competitions return helpful `isError` messages with fuzzy suggestions rather than throwing; matches with unknown (NA) scores are excluded from aggregates and reported; all queries are synchronous whole-dataset scans (single-digit ms, well under the spec's 2s/5s budgets). No persistence or external network access.
