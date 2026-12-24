# Flow

```mermaid
sequenceDiagram
    Client->>mcp.rs: tools/call natural_language_query {question}
    mcp.rs->>nl.rs: answer_query(store, question)
    nl.rs->>data.rs: canonical_team / teams_match (parse entities)
    nl.rs->>query.rs: standings / head_to_head / search_* (dispatch by intent)
    query.rs->>data.rs: iterate Store.matches / Store.players
    query.rs-->>nl.rs: TeamStats / Vec<Match> / Vec<Player>
    nl.rs-->>mcp.rs: formatted text answer
    mcp.rs-->>Client: 200 JSON-RPC {result.content[].text}
```

At startup `main.rs` loads all six CSVs into an in-memory `Store` (fatal error if any file is missing), then `mcp::run` reads newline-delimited JSON-RPC requests from stdin. A `tools/call` for `natural_language_query` is routed through `nl.rs:answer_query`, which classifies the question (head-to-head, "who won YYYY", home record, top players, derbies, average goals, biggest wins, …), normalises team names via `data.rs`, calls the matching pure function in `query.rs` over the loaded `Store`, and returns a formatted text block wrapped in an MCP `content` result. Structured tool calls (e.g. `search_matches`, `standings`) skip the NL layer and call the query engine directly. Notable: zero external crates (CSV/JSON/transport are hand-written); league-stat queries de-duplicate fixtures that repeat across the overlapping Brasileirão source files via a source-priority + (date, canonical teams) key; errors are returned as JSON-RPC errors or `isError` tool results rather than panicking.
