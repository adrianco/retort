# Flow

```mermaid
sequenceDiagram
    Client->>server.ex: {"method":"tools/call","params":{"name":"matches",...}}
    server.ex->>server.ex: JSON.decode + validate args vs inputSchema
    server.ex->>soccer.ex: Soccer.query(data, "matches", args)
    soccer.ex->>soccer.ex: filter merged matches (team/comp/season/date/venue)
    soccer.ex-->>server.ex: %{total, items}
    server.ex-->>Client: {"result":{"content":[{"type":"text","text":"<json>"}]}}
```

On startup `Server.main/1` calls `Data.load/1`, which parses every CSV once and builds an in-memory `%{players, sources}` map (including the derived `merged` source). The stdio loop reads newline-delimited JSON-RPC from `:stdio`; each request is decoded, matched against the four registered tool schemas, and its arguments are validated per-property before dispatch. Results are serialized as a JSON string nested inside an MCP `content` text block. Notifications (requests without an `id`) are silently dropped. Data access is fully in-memory and synchronous; there is no external API or database. Note: standard_io is set to `:latin1` and output is written with `IO.binwrite` so JSON.encode's UTF-8 bytes pass through unmodified.
