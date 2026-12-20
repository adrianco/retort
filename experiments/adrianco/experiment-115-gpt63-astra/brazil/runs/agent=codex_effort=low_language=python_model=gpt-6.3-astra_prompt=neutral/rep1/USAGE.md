# Brazilian soccer MCP

Use Python 3.10+ with the standard library. Run `python3 -m unittest` from this directory.
Configure an MCP host with absolute paths, for example

```json
{"mcpServers":{"soccer":{"command":"/usr/bin/python3","args":["/absolute/path/server.py"]}}}
```

The host LLM translates questions into tool calls and keeps follow-up context.
The process loads the six local CSVs at startup. Normalized club names link
players and fixtures, which link to competitions and seasons. No network is needed.

- Use `matches` for fixtures, brackets by stage, selected derbies and biggest wins.
  Pass a CSV filename as source to inspect that dataset independently.
- Use `statistics` for comparisons. For example use team Flamengo and opponent
  Fluminense for Flamengo's record in both directions. Group by season for trends.
  For away leaders use venue away and rank_by win_rate.
- Use `standings` for calculated league positions. Ties use wins, goal difference
  and goals scored. Disciplinary adjustments and further tiebreakers are unavailable.
- Use `search_players` for FIFA rankings and linked club fixtures. Exact normalized
  clubs take priority over substring searches. Some clubs are absent from FIFA.
  The snapshot does not establish participation in a particular match.

Match and player pages use limit and offset. Scores exclude unknown results from
aggregations. Dedicated league files take priority over overlapping extended data.
Serie A and Copa do Brasil merge by season and ordered clubs to accommodate
different timestamps. Other competitions use date and ordered clubs. Name aliases
are heuristic and ambiguous names may merge or split clubs. Cup finals use round
numbers through 2020 and extended file dates thereafter. Coverage varies, including
377 Serie A games in 2023. See TASK.md for dataset credits and licenses.
