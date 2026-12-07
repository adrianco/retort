# Flow

```mermaid
sequenceDiagram
    Client->>mcp.rs: {"method":"tools/call","params":{"name":"standings","arguments":{"season":2023}}}
    mcp.rs->>tools.rs: call(db, "standings", args)
    tools.rs->>tools.rs: validate season (required), competition (default Brasileirão Série A)
    tools.rs->>query_matches.rs: db.standings(competition, season)
    query_matches.rs->>query_matches.rs: find_matches(filter) + Tally.add per team (3pts/win)
    query_matches.rs-->>tools.rs: sorted Vec<StandingRow>
    tools.rs->>render.rs: render::standings(title, rows)
    render.rs-->>tools.rs: formatted text
    tools.rs-->>mcp.rs: Ok(String)
    mcp.rs-->>Client: {"result":{"content":[{"type":"text","text":...}],"isError":false}}
```

A `tools/call` request is parsed in `mcp.rs:handle_line`, dispatched through `handle_message` to `call_tool`, which validates the tool name against `tools::definitions()` and then calls `tools::call`. Each handler validates/coerces arguments (via `opt_str`/`opt_int`/`opt_season`/`opt_date`/`opt_team`/`opt_venue`), runs the corresponding query method on the in-memory `Database`, and renders the result as human-readable text. The whole dataset is loaded once at startup (`Database::load` → `load::load_dir`) into immutable `Vec<Match>`/`Vec<Player>`, so every query is a linear scan — no index, no I/O per request.

Notable: tool errors are returned in-band as `isError:true` content rather than JSON-RPC errors (so the model can recover); notifications (no `id`) receive no response; team names are normalised (accent/case folding, state-code splitting, alias table) so spellings across the five match files compare equal. Standings and records are computed from match results, not stored.
