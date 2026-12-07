# Flow

```mermaid
sequenceDiagram
    Client->>mcp_server.cpp: tools/call {name:"ask", arguments:{question}}
    mcp_server.cpp->>tools.cpp: call_tool(ds, "ask", args)
    tools.cpp->>nl.cpp: answer_question(ds, question)
    nl.cpp->>nl.cpp: classify intent (teams, season, stat, player)
    nl.cpp->>query.cpp: search_matches / team_record / standings / search_players
    query.cpp-->>nl.cpp: results (vector<const Match*> / records)
    nl.cpp->>report.cpp: format_*(results)
    report.cpp-->>nl.cpp: text
    nl.cpp-->>tools.cpp: answer text
    tools.cpp-->>mcp_server.cpp: ToolResult{text, is_error=false}
    mcp_server.cpp-->>Client: {result:{content:[{type:text,text}], isError:false}}
```

A `tools/call` for the `ask` tool is dispatched by `call_tool` to `answer_question`, which classifies the natural-language question, routes it to the matching query function in `query.cpp` (match search, team record, standings, head-to-head, goal stats, or player search), formats the result through `report.cpp`, and wraps it back into an MCP `tools/call` result. The dataset is loaded once at startup (`load_dataset`) and held immutably in `McpServer`; all queries are read-only in-memory scans. Argument parsing happens at the tool boundary (`Args` class) so malformed input becomes a tool-level `isError:true` rather than a JSON-RPC protocol error. Notable: team names are normalized (state suffix / accents / full official names) before matching, and the same game appearing in multiple source files is deduplicated at load time.
