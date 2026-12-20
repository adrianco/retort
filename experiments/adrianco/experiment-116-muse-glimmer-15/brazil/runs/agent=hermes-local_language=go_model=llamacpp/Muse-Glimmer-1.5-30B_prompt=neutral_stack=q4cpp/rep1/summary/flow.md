# Flow

Most representative path: an MCP client calls the `ask` tool with a natural-language question.

```mermaid
sequenceDiagram
    Client->>mcp.go: tools/call {name:"ask", arguments:{question}}
    mcp.go->>mcp.go: dispatch("tools/call") -> callTool("ask")
    mcp.go->>natural.go: store.AnswerQuestion(q)
    natural.go->>normalize.go: NormalizeString / detectTeams / FindYear / detectCompetition
    natural.go->>query.go: route to typed query (e.g. Standings / HeadToHead / SearchPlayers)
    query.go->>store.go: linear scan over store.Matches / store.Players
    store.go-->>query.go: result structs
    query.go-->>natural.go: result
    natural.go->>format.go: Format* -> human-readable text
    format.go-->>mcp.go: text
    mcp.go-->>Client: {content:[{type:"text", text}]}
```

On startup `main.go` calls `store.go:Load("data/kaggle")`, which reads all six CSVs,
normalizes team names, parses multiple date formats, sorts by date, and deduplicates
matches that appear in several files within a ±48h window (so standings are not
double-counted). `ask` parses the question heuristically and routes to one typed query;
when it cannot route, it reports what it understood rather than inventing an answer.
Queries are linear scans over ~17k matches / ~18k players held in memory — well inside
the spec's <2s/<5s budgets. There is no network access and no external dependency.
