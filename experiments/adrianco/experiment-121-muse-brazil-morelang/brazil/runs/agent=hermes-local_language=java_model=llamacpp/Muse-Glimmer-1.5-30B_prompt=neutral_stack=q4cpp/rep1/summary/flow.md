# Flow

```mermaid
sequenceDiagram
    Client->>McpServer: tools/call {name:"head_to_head", args}
    McpServer->>McpServer: handle() -> callTool() -> dispatch()
    McpServer->>QueryService: headToHead(a, b, comp, season)
    QueryService->>QueryService: searchMatches() filter by team pair
    QueryService->>TeamNormalizer: matches(team, query)
    TeamNormalizer-->>QueryService: normalized match
    QueryService-->>McpServer: HeadToHead(matches, aWins, bWins, draws)
    McpServer-->>Client: JSON-RPC result {content:[{type:"text", text}]}
```

On startup `Main` loads all six Kaggle CSVs via `DataLoader.load()`, which de-duplicates overlapping fixtures (same teams + score within 2 days) in a fixed source-priority order, and builds a `QueryService`. A `tools/call` request is parsed by the hand-rolled `Json` parser, routed through `handle` → `callTool` → `dispatch`, which maps the tool name to the matching `QueryService` method; team/competition arguments are normalized (accent/state-suffix stripping) before filtering. Results are serialized back as an MCP text-content result. No external dependencies are used (only JUnit at test scope); JSON and CSV parsing are hand-written. Errors map to JSON-RPC error codes (-32700/-32600/-32601/-32603).
