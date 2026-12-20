# Flow

```mermaid
sequenceDiagram
    Client->>server.py: ask_question("Who won the 2019 Brasileirao?")
    server.py->>soccer.data: _data() (lru_cache; load 6 CSVs once)
    soccer.data-->>server.py: SoccerData (matches, players, de-duped)
    server.py->>soccer.queries: answer_question(data, question)
    soccer.queries->>soccer.normalize: fold/normalize_competition, extract year+teams
    soccer.queries->>soccer.queries: standings(data, "Brasileirao", 2019)
    soccer.queries->>soccer.formatting: format_standings(...)
    soccer.formatting-->>server.py: text table
    server.py-->>Client: standings string (Flamengo 90 pts — Champion)
```

A tool call lazily loads all six CSVs on first use via an `lru_cache`'d `SoccerData` (de-duplicating cross-source matches within ±2 days). `answer_question` normalizes the text, pulls out year(s), competition, and team names, then dispatches through an ordered if/elif chain to the matching query function and renders the result with a `format_*` helper. Standings, stats, and averages are all computed from match rows at query time — nothing is hardcoded. The same query functions back both the MCP tools and the `python -m soccer ask` CLI. Deviations worth noting: the NL router is a hand-ordered keyword chain (no parser), and some of its branch conditions mix `and`/`or` without parentheses, so a few less-common phrasings can fall through to earlier branches — the 22 spec sample questions are covered by tests, but coverage is 82%, leaving router branches unexercised.
