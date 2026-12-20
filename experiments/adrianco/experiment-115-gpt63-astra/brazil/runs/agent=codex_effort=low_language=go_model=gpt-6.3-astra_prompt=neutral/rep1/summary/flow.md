# Flow

```mermaid
sequenceDiagram
    Client->>main.go: tools/call {name:"matches", arguments}
    main.go->>main.go: handle() validate JSON-RPC + args vs catalog schema
    main.go->>query.go: Query.run(g, "matches")
    query.go->>query.go: normalize competition, keys, dates; filter g.Matches
    query.go->>query.go: aggregate Records, sort, page()
    query.go-->>main.go: Obj{fixtures, matches, records, ...}
    main.go-->>Client: {content:[{type:text, text:json}], isError:false}
```

A client first sends `initialize` (the server echoes a supported protocolVersion), then `tools/list` to discover the five tools, then `tools/call`. For a `tools/call`, `handle()` validates the envelope, confirms the tool name, unmarshals arguments both into a generic map (to reject unknown/typed-wrong keys against the tool's JSON schema) and into the typed `Query` struct, then calls `Query.run`. `run` normalizes the competition name, folds/normalizes team-name keys, parses dates (ISO or DD/MM/YYYY), filters the pre-merged match slice, aggregates win/loss/draw `Record`s and a home-team summary, sorts, paginates, and returns a result object serialized to JSON text.

Notable: data is loaded once at startup (`load()`) and held in memory, so queries are pure in-memory scans — well within the <2s/<5s budgets the tests assert. Validation is thorough (unknown tool, unknown/typed-wrong argument, enum choices, reversed date range, negative pagination all produce JSON-RPC errors). The five source match CSVs are de-duplicated at load time by (season, competition, home/away key) with a 24h window for cup kickoffs crossing midnight. Goals are `*int`, so unplayed/unknown fixtures are distinguished from 0-0.
