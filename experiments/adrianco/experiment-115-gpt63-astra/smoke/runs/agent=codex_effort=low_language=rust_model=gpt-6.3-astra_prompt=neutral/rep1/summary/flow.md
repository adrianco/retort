# Flow

```mermaid
sequenceDiagram
    Client->>main.rs: {"method":"tools/call","params":{"name":"matches","arguments":{...}}}
    main.rs->>rpc(): parse JSON-RPC line
    rpc()->>Graph::query(): name="matches", args
    Graph::query()->>Graph.games: filter by team/comp/season/date/stage
    Graph::query()->>page(): sort latest-first, apply limit/offset
    page()-->>Graph::query(): {total, offset, results}
    Graph::query()-->>rpc(): Value
    rpc()-->>Client: {"result":{"content":[{"type":"text","text":"..."}],"isError":false}}
```

At startup `Graph::load()` reads all six CSVs from `data/kaggle/` once (`CARGO_MANIFEST_DIR`-relative), building an in-memory vector of merged `Game`s (deduplicating the overlapping league/extended feeds) and a rating-sorted `Player` vector. The stdio loop then reads one JSON-RPC request per line. A `tools/call` is dispatched by tool name into `Graph::query()`, which filters the pre-loaded in-memory collections, aggregates where needed (`Record`), paginates via `page()`, and returns a JSON payload serialized into an MCP text-content block.

Notable: entirely in-memory and synchronous — no external API calls, no async, no database. Extensive accent/alias normalization for Brazilian team names. Errors from `query()` become `isError:true` tool results rather than JSON-RPC errors; malformed JSON lines yield a `-32700` parse error. The whole program is one file with no separate library boundary.
