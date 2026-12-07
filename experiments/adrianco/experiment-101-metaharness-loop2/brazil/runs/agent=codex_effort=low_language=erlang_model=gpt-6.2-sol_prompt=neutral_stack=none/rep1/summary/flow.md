# Flow

```mermaid
sequenceDiagram
    Client->>soccer_mcp.erl: {"method":"tools/call","params":{"name":"find_matches",...}}
    soccer_mcp.erl->>soccer_mcp.erl: decode/handle (validate jsonrpc/id)
    soccer_mcp.erl->>soccer_query.erl: run("find_matches", Args, Data)
    soccer_query.erl->>soccer_query.erl: validate args vs schema
    soccer_query.erl->>soccer_query.erl: matches(Args, Data) filter + sort + page
    soccer_query.erl-->>soccer_mcp.erl: {ok, Result}
    soccer_mcp.erl-->>Client: {"result":{"content":[{"type":"text","text":"{json}"}],"isError":false}}
```

On startup `soccer_mcp:main/1` loads the dataset once via `soccer_data:load/1` (default `data/kaggle`), then loops reading one JSON-RPC line at a time. Each `tools/call` is validated against the tool's JSON schema (`soccer_query:validate/3`), executed against the in-memory, pre-normalized match/player lists, serialized to JSON and wrapped in the MCP text-content envelope. There is no network or disk access per request — all six CSVs are parsed, normalized (team aliasing, date formats, UTF-8 fold), and duplicate fixtures merged across sources at load time, so every query is a pure in-memory list comprehension. Errors surface two ways: malformed/invalid JSON-RPC as protocol-level `error` objects, and tool-level failures (bad arguments, invalid dates) as `isError:true` tool results rather than exceptions.
