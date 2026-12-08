# Flow

```mermaid
sequenceDiagram
    Client->>core.clj: start (clojure -M:run)
    core.clj->>data.clj: load-dataset(dir)
    data.clj->>normalize.clj: parse-team / parse-date / parse-competition
    data.clj-->>core.clj: {:matches :players :sources}
    core.clj->>mcp.clj: serve(ds, stdin, stdout)
    Client->>mcp.clj: {"method":"tools/call","params":{"name":"head_to_head",...}}
    mcp.clj->>tools.clj: call-tool(ds, name, arguments)
    tools.clj->>queries.clj: head-to-head(ds, opts)
    queries.clj->>normalize.clj: parse-team (accent/state folding)
    queries.clj-->>tools.clj: {:team-a :team-b :a-wins ...}
    tools.clj-->>mcp.clj: {:content [{:type "text" :text "..."}] :isError false}
    mcp.clj-->>Client: {"jsonrpc":"2.0","id":n,"result":{...}}
```

On startup `core.clj` loads all six CSVs once via `data.clj:load-dataset`, which normalizes team names (state suffixes, accents), infers missing states from a club's dominant state, labels Copa do Brasil finals, and de-duplicates fixtures that appear in overlapping source files. The loaded dataset is held in memory and threaded as the first argument to every query. A `tools/call` request is dispatched by name through `tools.clj:call-tool`, which normalizes snake_case→kebab args, invokes a pure query in `queries.clj`, and formats the result as plain text for the LLM. Invalid arguments surface as MCP tool errors (`:isError true`) rather than protocol errors so the model can retry. stdout carries protocol messages only; diagnostics go to stderr.
