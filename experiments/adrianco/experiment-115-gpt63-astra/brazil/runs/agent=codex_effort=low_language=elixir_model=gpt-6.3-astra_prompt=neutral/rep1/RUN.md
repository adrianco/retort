# Brazilian soccer MCP

Use Elixir 1.18+ with OTP 27+. Run `mix test` and `mix escript.build` from this directory. No dependencies or API keys are needed. Start `./soccer` here or configure a stdio MCP host with absolute paths.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "/absolute/path/soccer",
      "args": ["/absolute/path/data/kaggle"]
    }
  }
}
```

The host LLM turns questions into tool calls and formats answers. The server reads newline-delimited JSON-RPC on stdin. For example, ask when Flamengo last played Corinthians.

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"matches","arguments":{"team":"Flamengo","opponent":"Corinthians","limit":1}}}
```

Use `tools/list` for schemas. Matches, standings and players return total and items. Advance offset by the number returned. For head-to-head results, statistics reports the first team's perspective. Use group_by for trends. Player club records link the FIFA snapshot to historical matches by normalized club name and do not establish player appearances.

The merged view uses historical league games through 2011, the dedicated league through 2022, cup and Libertadores schedules, and extended data for later coverage and lower divisions. Extended results can fill missing scores by home/away pair and competition within one day or the same league season. Cup final labels use round numbers and later fixture dates. Source-specific queries preserve overlaps. Use details for raw fields, including stadium or corners where available. See TASK.md for dataset credits and licenses.

Names use accent-insensitive aliases. Ambiguous clubs may coincide and derby coverage is limited to the groups in lib/soccer.ex. Tables use points, wins, goal difference, goals scored and alphabetical order. Missing scores are excluded. Partial seasons (including 377 Série A games in 2023), deductions, head-to-head tiebreaks and shootouts can affect conclusions. Individual goal scorers are unavailable.
