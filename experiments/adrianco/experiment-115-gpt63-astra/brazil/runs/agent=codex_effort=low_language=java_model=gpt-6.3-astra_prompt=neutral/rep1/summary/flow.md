# Flow

```mermaid
sequenceDiagram
    Client->>Soccer.respond: {"method":"tools/call","params":{"name":"matches",...}}
    Soccer.respond->>Soccer.call: params
    Soccer.call->>Soccer.schema: validate args against tool schema
    Soccer.call->>Soccer.query: tool, args
    Soccer.query->>fixtures: candidate matches for team
    fixtures-->>Soccer.query: List<Match>
    Soccer.query->>Soccer.query: filter by comp/season/date/venue/derby, sort, page
    Soccer.query-->>Soccer.call: {total, rows}
    Soccer.call-->>Soccer.respond: content (JSON text, isError=false)
    Soccer.respond-->>Client: {"jsonrpc":"2.0","id":...,"result":...}
```

At startup `Soccer()` reads the six CSVs under `data/kaggle/`, normalizes team names (accent-folding + state-suffix/alias stripping), merges Série A fixtures across league/history/extended sources into one authoritative match list, infers cup finals, and indexes fixtures by club. Each `tools/call` request is parsed, the named tool's argument schema validates every supplied key, and `query()` filters the candidate matches (narrowed via the `fixtures` index when a team is given), then sorts and paginates. `statistics` additionally accumulates `Stats` per team/group to produce W/L/D records and standings. Errors are returned as JSON-RPC errors or tool results with `isError=true` rather than thrown. The implementation is dense and single-file; it adds input validation, pagination, and multi-source deduplication beyond the literal spec.
