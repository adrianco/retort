# Flow

```mermaid
sequenceDiagram
    Client->>server.ts: {"method":"tools/call","params":{"name":"team_stats",...}}
    server.ts->>server.ts: handleMessage() dispatch
    server.ts->>data.ts: callTool() -> SoccerData.teamStats(team, opts)
    data.ts->>data.ts: allMatches() -> searchMatches() filter + normalize keys
    data.ts-->>server.ts: TeamStats {W/D/L, goals, winRate}
    server.ts->>format.ts: fmtStats() / textResult()
    format.ts-->>server.ts: {content:[{type:"text",...}], structuredContent, isError:false}
    server.ts-->>Client: {"jsonrpc":"2.0","id",...,"result"}
```

On startup `index.ts` calls `startServer()`, which eagerly constructs `SoccerData` (synchronously reading and parsing all 6 CSVs into memory) before reading stdin. The server buffers newline-delimited JSON on stdin, parses each line, and routes via `handleMessage`. A `tools/call` is dispatched by `callTool`'s switch to the matching `SoccerData` method; results are wrapped by `format.ts:textResult` into an MCP content envelope (text + `structuredContent`). Errors inside `callTool` are caught and returned as `isError:true` rather than throwing. Parse failures return a JSON-RPC `-32700`. The `query` tool routes free-text questions through `query.ts:answerQuestion`, a deterministic pattern matcher that resolves team names against names present in the data (longest-first) and falls back to a structured "could not determine intent" message rather than guessing. Notable: data load is synchronous and in-memory (no DB, zero runtime dependencies); standings deliberately use a single source per season to avoid double-counting overlapping files.
