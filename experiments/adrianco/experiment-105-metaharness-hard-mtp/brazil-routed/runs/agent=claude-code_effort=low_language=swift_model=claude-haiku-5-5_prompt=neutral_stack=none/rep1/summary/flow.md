# Flow

```mermaid
sequenceDiagram
    Client->>main.swift: JSON-RPC line (stdin)
    main.swift->>MCPServer: process(line:)
    MCPServer->>MCPServer: decode JSONValue, dispatch method
    MCPServer->>ToolCatalog: tool.handler(args, db)  (tools/call)
    ToolCatalog->>SoccerDatabase: findMatches / standings / findPlayers ...
    SoccerDatabase-->>ToolCatalog: [Match] / [TeamRecord] / [Player]
    ToolCatalog->>Format: render to plain text
    Format-->>MCPServer: text
    MCPServer-->>main.swift: JSON-RPC result {content:[text], isError}
    main.swift-->>Client: reply line (stdout)
```

At startup `main.swift` calls `DataLoader.load` to read the six Kaggle CSVs into a `SoccerDatabase` (de-duplicating overlapping Brasileirão rows), logging per-source counts to stderr. It then loops over stdin lines, handing each to `MCPServer.process(line:)`. The server decodes the line as a `JSONValue`, answers `initialize`/`ping`/`tools/list` directly, and for `tools/call` looks up the named `ToolSpec`, parses/validates arguments via `ToolArguments`, runs the handler against the in-memory `SoccerDatabase`, and wraps the formatted text in an MCP tool result. Tool-level failures (bad/missing arguments) are returned as tool results with `isError=true`; only malformed JSON, invalid requests, unknown methods, and unknown tools become JSON-RPC protocol errors. Notifications (no `id`) and client responses produce no reply.
