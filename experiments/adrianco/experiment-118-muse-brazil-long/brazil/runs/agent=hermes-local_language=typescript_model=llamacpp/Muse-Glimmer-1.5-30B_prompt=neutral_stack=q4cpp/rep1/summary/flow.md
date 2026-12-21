# Flow

```mermaid
sequenceDiagram
    Client->>server.ts: tools/call "ask" {question}
    server.ts->>format.ts: answerQuestion(store, question)
    format.ts->>format.ts: normalizeText(q), extract year/competition/teams
    format.ts->>store.ts: headToHead / standings / teamStats / searchPlayers ...
    store.ts-->>format.ts: Match[] / TeamStats / StandingRow[] / Player[]
    format.ts-->>server.ts: formatted text answer
    server.ts-->>Client: { content: [{ type: "text", text }] }
```

On startup `server.ts:createServer` calls `loaders.ts:loadAll(dataDir)`, which parses the 6 CSVs with the hand-rolled `csv.ts` parser, canonicalizes team/competition names via `normalize.ts`, and de-duplicates fixtures that recur across source files (unordered teams + score within a 7-day window, first-loaded kept). The result populates a single `SoccerStore` held in a closure, so all tool calls query already-loaded in-memory arrays with no per-request I/O.

The representative path above is the `ask` tool: `answerQuestion` is a rule-based router that extracts a year, a competition keyword, known team names (longest-match-first), and a player hit, then dispatches to the matching `SoccerStore` method and formats the result. The typed tools (`search_matches`, `head_to_head`, `standings`, etc.) call the same store methods directly with structured zod-validated inputs. Notable: all team/competition matching is accent- and suffix-insensitive; standings and team records are computed from match rows rather than stored; there is no persistence, caching, or external network access.
