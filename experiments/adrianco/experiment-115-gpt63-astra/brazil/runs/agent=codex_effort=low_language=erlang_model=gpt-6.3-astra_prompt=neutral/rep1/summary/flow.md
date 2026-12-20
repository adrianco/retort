# Flow

```mermaid
sequenceDiagram
    Client->>soccer_mcp: {"method":"tools/call","name":"matches",...}
    soccer_mcp->>soccer_mcp: lookup tool in tools(), check required + validate args vs schema
    soccer_mcp->>soccer: query(<<"matches">>, Args, DB)
    soccer->>soccer: select source rows, filter by team/venue/competition/season/date/stage
    soccer->>soccer: order (latest/earliest/biggest) + paginate
    soccer-->>soccer_mcp: #{total, items}
    soccer_mcp-->>Client: {result:{content:[{text}],structuredContent}}
```

A `tools/call` request is parsed from a stdin line by `soccer_mcp:loop/1`, dispatched through `handle/2`. The handler locates the named tool in `tools()`, verifies all `required` keys are present, and validates every supplied argument against its JSON-schema entry (type/enum/min-max) before executing — a failing validation raises and is caught as a `-32602` error. The query itself runs in `soccer:query/3` against the already-loaded in-memory `DB` (loaded once at `start/0`), so no I/O happens per request. Results are returned both as a JSON text block and as `structuredContent`. Data loading (`soccer_data:load/0`) normalizes team names (NFD accent stripping, state-suffix removal, alias table) and merges overlapping feeds so duplicate fixtures collapse to one row. Notable: strict schema validation up front; all queries synchronous over preloaded data; dedup logic is date-tolerant (±1 day) for cup matches crossing midnight.
