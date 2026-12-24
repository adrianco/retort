# Flow

```mermaid
sequenceDiagram
    Client->>mcp_server.py: tools/call {name:"standings", args:{season:2019}}
    mcp_server.py->>store.py: get_default_store()
    store.py->>loaders.py: load_all(data/kaggle)
    loaders.py->>normalize.py: parse_date / team_key (per row)
    loaders.py->>loaders.py: _dedupe(matches)
    loaders.py-->>store.py: (matches, players, counts)
    mcp_server.py->>store.py: standings(season=2019)
    store.py->>store.py: aggregate points/W/D/L, sort table
    store.py-->>mcp_server.py: {standings:[…]}
    mcp_server.py-->>Client: JSON-RPC result {content:[{type:text}]}
```

A `tools/call` request is dispatched by `handle_request` → `call_tool`, which
looks the tool name up in `_HANDLERS` and invokes the matching `SoccerStore`
method. The store is built once (module-level singleton via `get_default_store`):
`load_all` reads the six CSVs into `Match`/`Player` dataclasses, normalizing team
names (state/accent/alias) and dates (ISO, ISO+time, DD/MM/YYYY), then `_dedupe`
drops fixtures duplicated across overlapping files (keyed on season + competition
group + ordered teams + score for round-robin; on date for knockout legs). The
query method aggregates in-memory and returns a JSON-serialisable dict, wrapped
as an MCP text-content result.

Notable: stdlib-only (no MCP SDK or pandas); synchronous, single-pass in-memory
aggregation; tool errors are converted to JSON-RPC error objects rather than
crashing the server loop. The natural-language `ask()` path is keyword/regex
intent detection over known team names, not an LLM call.
