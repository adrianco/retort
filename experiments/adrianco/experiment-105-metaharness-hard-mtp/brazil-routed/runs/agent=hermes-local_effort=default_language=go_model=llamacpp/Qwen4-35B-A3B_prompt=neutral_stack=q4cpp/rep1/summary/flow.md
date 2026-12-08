# Flow

```mermaid
sequenceDiagram
    Client->>server.go: {"method":"tools/call","params":{"name":"search_matches",...}}
    server.go->>server.go: handleLine (parse, validate jsonrpc/id)
    server.go->>tools.go: handleToolsCall → CallTool("search_matches", args)
    tools.go->>tools.go: build MatchFilter (getString/getInt/getBool)
    tools.go->>matches.go: Engine.SearchMatches(filter)
    matches.go->>engine.go: ResolveTeam / ResolveCompetition
    engine.go-->>matches.go: canonical keys (or ResolutionError)
    matches.go->>dataset: ByTeam / ByCompetitionSeason index lookup
    dataset-->>matches.go: candidate match IDs
    matches.go->>matches.go: filter, sort, limit, Text() render
    matches.go-->>tools.go: MatchSearchResult
    tools.go-->>server.go: text, isError=false
    server.go-->>Client: {"result":{"content":[{"type":"text","text":...}],"isError":false}}
```

A `tools/call` for `search_matches` is parsed and validated by `handleLine`, dispatched through `handleToolsCall` to `CallTool`, which coerces the JSON arguments into a typed `MatchFilter` and calls `Engine.SearchMatches`. The engine resolves free-text team/competition names to canonical keys (returning a `ResolutionError` with candidate suggestions when ambiguous or unknown), narrows candidates via the prebuilt `ByTeam`/`ByCompetitionSeason` indexes, applies the remaining filters, sorts, limits, and renders a spec-shaped text block via `Result.Text()`. The text is wrapped in an MCP `content` item and returned. Tool-level problems (unknown team, empty result with guidance) come back as a normal result with `isError=true`; only an unknown tool name becomes a JSON-RPC protocol error.

Notable: all data is loaded once at startup by `LoadAll` into in-memory indexes, so every query is a pure traversal (no DB, no I/O per request); errors inside tools are reported as readable text rather than thrown; team-name resolution is substring-based with explicit ambiguity handling; there is no pagination beyond a `limit` cap; the server is single-threaded over the stdio line loop.
