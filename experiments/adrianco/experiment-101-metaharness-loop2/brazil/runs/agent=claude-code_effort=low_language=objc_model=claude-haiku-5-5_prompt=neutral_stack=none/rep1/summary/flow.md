# Flow

```mermaid
sequenceDiagram
    Client->>main.m: {"method":"tools/call","params":{"name":"search_matches",...}}
    main.m->>BSMCPServer: responseForLine:
    BSMCPServer->>BSToolRegistry: callToolNamed:arguments:
    BSToolRegistry->>BSToolRegistry: validate args (CommonMatchFilter, VenueArgument, ...)
    BSToolRegistry->>BSDataStore: matchesMatchingFilter:totalCount:
    BSDataStore->>BSTeamNames: keyForName: / normalizedText:
    BSDataStore-->>BSToolRegistry: [BSMatch] (sorted newest-first, limited)
    BSToolRegistry-->>BSMCPServer: {content:[{text}], isError:false}
    BSMCPServer-->>main.m: JSON-RPC result string
    main.m-->>Client: result line on stdout
```

On startup `main.m` loads the six CSVs via `BSDataStore storeWithDataDirectory:` (parsing with `BSCSVParser`, normalizing team names and dates, de-duplicating cross-file matches), prints per-file row counts to stderr, then reads JSON-RPC lines from stdin. Each `tools/call` is routed through `BSMCPServer` to `BSToolRegistry`, which validates and coerces arguments at the protocol boundary (type checks, length/range limits, date normalization), runs a linear scan over the in-memory match/player arrays in `BSDataStore`, and formats a human-readable text answer matching the shapes in TASK.md. Protocol traffic goes to stdout; diagnostics to stderr. Invalid arguments produce a tool-level `isError:true`; unknown methods/tools produce JSON-RPC errors (-32601 / -32602). No persistence or network access — all queries are in-memory scans over ~25k matches and ~18k players.
