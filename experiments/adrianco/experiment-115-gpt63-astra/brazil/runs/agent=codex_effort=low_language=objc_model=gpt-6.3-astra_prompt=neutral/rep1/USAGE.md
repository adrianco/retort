# Brazilian soccer MCP server

Run `make` on macOS with Xcode command line tools. Run `make test` with Python 3.
Launch `./soccer` from this directory or configure a stdio MCP client with absolute paths.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "/path/to/project/soccer",
      "args": ["/path/to/project/data/kaggle"]
    }
  }
}
```

The client LLM translates questions to tool calls and summarizes the returned JSON.
The in-memory graph links fixtures to clubs, competitions and seasons, and FIFA players to clubs by normalized name. No network or API key is required.

| Question | Tool | Arguments |
|---|---|---|
| When did Flamengo last play Corinthians? | matches | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| How did Palmeiras perform in each competition? | statistics | `{"team":"Palmeiras","groupBy":"competition"}` |
| Which Brazilian forwards have the highest ratings? | players | `{"nationality":"Brazil","position":"forward","details":true}` |
| Who led Serie A in 2019? | standings | `{"season":2019}` |
| How did Grêmio play and who is in its FIFA roster? | statistics | `{"team":"Grêmio","includePlayers":true}` |

Use tools/list for filters. Page with offset and limit (default 20, maximum 100).
For full source fields, set details on matches or players. Source names omit .csv.
See TASK.md for dataset attribution and licenses.

## Interpretation

- Combined Serie A results use historical records through 2019, then Brasileirão records with extended results filling gaps and later years. Extended rows use calendar years with a correction for early 2021. Cup overlap is matched by competition, season and ordered clubs. Aliases and season boundaries are approximate. Use source to isolate any export. Dates follow each source's local representation.
- Unknown scores are omitted from aggregates. A missing date is empty and unknown season is zero. Cup finals are inferred from numbered rounds for 2012–2020. Derby filtering covers a curated set of Brazilian rivalries.
- Standings use 3/1/0 points and break ties by wins, goal difference, goals scored, then name. Interpret as calculated tables only. Coverage can be incomplete (377 Serie A results in 2023). Knockout outcomes, official relegation decisions and individual goal scorers cannot reliably be inferred.
- FIFA is a separate snapshot with incomplete club coverage, including no Flamengo roster. Club search allows substrings. A roster link does not establish participation in a fixture.
