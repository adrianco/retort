# Flow

```mermaid
sequenceDiagram
    participant Client as LLM/MCP client
    participant Server as server.ts
    participant Query as queries.ts
    participant Store as data.ts (DataStore)
    participant Fmt as format.ts

    Note over Server,Store: startup: main() builds DataStore, loads 6 CSVs, builds canonical set + indexes
    Client->>Server: call tool search_matches {team, competition, season}
    Server->>Server: resolveFamily(competition) via normalize.ts
    Server->>Query: searchMatches(store, filters)
    Query->>Store: matchesForTeamKey / canonical, normalizeTeam(query)
    Store-->>Query: MatchRecord[]
    Query-->>Server: MatchSearchResult
    Server->>Fmt: formatMatchSearch(res)
    Fmt-->>Server: text
    Server-->>Client: { content: [{ type: "text", text }] }
```

At startup `main()` constructs a `DataStore`, which reads the five match CSVs and the
FIFA player CSV through `csv.ts`, normalises every row with `normalize.ts`
(team keys, accent folding, multi-format dates), then derives a deduplicated `canonical`
match set (one primary source per competition-family/season) plus team/club indexes. The
server registers 11 MCP tools. A representative request — `search_matches` for a team in
a season — first resolves the competition string to a family (returning an error result
on an unknown value), calls the pure `searchMatches` query against the indexed store, and
passes the result object to `format.ts` for text rendering before returning it as MCP
tool content.

Deviations from common patterns worth noting: the server speaks MCP over stdio rather
than HTTP, with all diagnostics forced to stderr to keep stdout clean for JSON-RPC.
There is no database or network — all data is held in memory and loaded synchronously at
startup. Tool handlers wrap calls in try/catch and surface failures as `isError` text
results rather than throwing. Competition/team inputs are normalised and validated;
player queries for clubs absent from the FIFA extract return an explicit "not in dataset"
message (`emptyClubMessage`) rather than an empty list.
