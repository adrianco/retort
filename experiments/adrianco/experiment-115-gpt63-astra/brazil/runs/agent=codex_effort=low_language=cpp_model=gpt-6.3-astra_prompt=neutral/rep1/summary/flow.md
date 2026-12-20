# Flow

```mermaid
sequenceDiagram
    Client->>main: {"method":"tools/call","name":"statistics",args}
    main->>dispatch: parse JSON-RPC line
    dispatch->>call: validate name + args vs schema()
    call->>query: query("statistics", args)
    query->>matches: iterate combined/source index, filter
    matches-->>query: filtered fixtures + Record tally
    query-->>call: {rows, home, away, fixtures, total} json
    call-->>dispatch: {content:[{type:text,text:json}]}
    dispatch-->>main: JSON-RPC response
    main-->>Client: response line
```

On startup `main()` calls `load("data/kaggle")`, reading all 6 CSVs into `matches` / `players` and building the de-duplicated `combined` fixture index (soccer.cpp:116). Each stdin line is parsed as JSON-RPC; `dispatch()` routes by method. A `tools/call` goes through `call()`, which rebuilds the tool's JSON schema and validates every argument (type, enum, numeric bounds, date parseability) before `query()` runs. `query()` applies team/competition/season/date/stage/venue/derby filters, tallies win/loss/draw `Record`s, sorts, and paginates via the `Page` helper. Notable: no external network access (data-file only), manual `json-c` memory management with explicit `json_object_put`, and a single hand-rolled CSV parser handling quotes and accent folding.
