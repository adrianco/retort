# Flow

```mermaid
sequenceDiagram
    Client->>brazil_soccer_mcp: {"method":"tools/call","name":"find_matches",...}
    brazil_soccer_mcp->>brazil_soccer_tools: call(Name, Args)
    brazil_soccer_tools->>brazil_soccer_tools: with_opts/collect (validate + type args)
    brazil_soccer_tools->>brazil_soccer_query: find_matches(Opts)
    brazil_soccer_query->>brazil_soccer_data: dataset() (persistent_term)
    brazil_soccer_data-->>brazil_soccer_query: #{matches, players, teams}
    brazil_soccer_query->>brazil_soccer_query: resolve team names, filter, sort_recent, sublist
    brazil_soccer_query-->>brazil_soccer_tools: {ok, #{total, matches}}
    brazil_soccer_tools-->>brazil_soccer_mcp: {ok, rendered text}
    brazil_soccer_mcp-->>Client: {"result":{"content":[{"type":"text","text":...}],"isError":false}}
```

At startup `main/1` loads the six CSVs once via `brazil_soccer_data:load/1` into a `persistent_term`, then reads one JSON-RPC message per line from stdin. A `tools/call` dispatches to `brazil_soccer_tools:call/2`, which validates/types the JSON arguments at the boundary (`with_opts`/`normalise`), calls the matching `brazil_soccer_query` function, and renders the result as plain text wrapped in an MCP `content` block. Queries read the shared dataset by `persistent_term` without copying. Team names are resolved through `brazil_soccer_names` with accent/state handling; ambiguous names are reported as errors rather than guessed, and invalid arguments surface as `isError:true` tool results (not protocol errors). Logging goes to stderr so stdout carries only protocol messages.
