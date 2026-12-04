# Flow

```mermaid
sequenceDiagram
    Client->>main.swift: {"method":"tools/call","params":{"name":"head_to_head",...}}
    main.swift->>MCPServer: handle(line:)
    MCPServer->>MCPServer: dispatch("tools/call")
    MCPServer->>ToolRegistry: call(name:arguments:)
    ToolRegistry->>ToolArguments: validate team/opponent
    ToolRegistry->>SoccerDatabase: headToHead(team, opponent, filter)
    SoccerDatabase->>SoccerDatabase: findMatches + perspective()
    SoccerDatabase-->>ToolRegistry: (record, matches)
    ToolRegistry->>Formatting: matchList + summary
    Formatting-->>ToolRegistry: plain-text answer
    ToolRegistry-->>MCPServer: String
    MCPServer-->>Client: {"result":{"content":[{"type":"text",...}],"isError":false}}
```

At startup `main.swift` calls `DataLoader.load`, which parses the five match CSVs and the FIFA player CSV via `CSVParser`, normalises team names with `TextNormalizer`, dedupes fixtures, and builds a `SoccerDatabase`. It then reads newline-delimited JSON-RPC from stdin in a loop. For a `tools/call` request, `MCPServer` dispatches to `ToolRegistry`, which validates arguments through `ToolArguments`, runs the query against the in-memory `SoccerDatabase` (pure functions over the loaded arrays), and formats the result as plain text via `Formatting`. Tool-level failures are returned inside the result as `isError: true` rather than as JSON-RPC errors, per the MCP spec. Queries are linear scans over in-memory arrays; there is no index, but the datasets are small enough that this stays within the spec's latency targets.
