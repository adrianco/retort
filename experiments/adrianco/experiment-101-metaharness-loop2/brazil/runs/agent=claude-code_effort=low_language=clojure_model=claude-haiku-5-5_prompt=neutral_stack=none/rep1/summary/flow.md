# Flow

```mermaid
sequenceDiagram
    Client->>mcp.clj: tools/call find_matches {team,opponent,limit}
    mcp.clj->>mcp.clj: call-tool decodes args
    mcp.clj->>query.clj: find-matches db opts
    query.clj->>query.clj: filter-matches (team/comp/season/date/venue)
    query.clj->>normalize.clj: parse-team / resolve-competition
    normalize.clj-->>query.clj: folded base + state
    query.clj-->>mcp.clj: {:total n :matches [...]}
    mcp.clj->>format.clj: matches-text result title
    format.clj-->>mcp.clj: plain-text answer
    mcp.clj-->>Client: {result {content [{type text}]}}
```

A `tools/call` request for `find_matches` is parsed in `mcp.clj:handle-line`, dispatched by `call-tool`, which coerces arguments (ints, dates) and calls `query/find-matches`. That runs the shared `filter-matches` predicate over the in-memory match vector, normalizing each query team through `normalize/parse-team` (accent/case/affix folding, state disambiguation) and competition text through `resolve-competition`. The pure result map is handed to `format/matches-text` for a human-readable answer, wrapped in an MCP `content` text block, and serialized back as JSON-RPC. Datasets are loaded once at startup by `core.clj:-main` via `data/load-db`, which merges all five match CSVs (de-duplicating orientation-independent results within a 3-day window and filling dominant states) plus the FIFA player CSV. Errors inside a tool are caught and returned as `isError: true` results rather than crashing the server; malformed JSON yields a `-32700` parse error and the loop continues.
