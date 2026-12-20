# Brazilian Soccer MCP with spec and basic data sets

## Specification
brazilian-soccer-mcp-guide.md

## Data Sources
Kaggle data can't be downloaded without an account so these (freely available with attribution) data sets have been downloaded for use here:

https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro
- License: Attribution 4.0 International (CC BY 4.0)
- data/kaggle/Brasileirao_Matches.csv
- data/kaggle/Brazilian_Cup_Matches.csv
- data/kaggle/Libertadores_Matches.csv

https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches
- License: CC0: Public Domain
- data/kaggle/BR-Football-Dataset.csv

https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019
- License: World Bank - Attribution 4.0 International (CC BY 4.0)
- data/kaggle/novo_campeonato_brasileiro.csv

https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data
- License: Apache 2.0
- data/kaggle/fifa_data.csv

## Running the Go MCP server

Use Go 1.22 or newer. All dependencies are in the standard library.

```sh
go test ./...
go build -o soccer .
./soccer -data data/kaggle
```

The server reads one JSON-RPC message per line on stdin. For natural language
questions, register it with an MCP client connected to an LLM. Replace both
paths with absolute paths for this checkout.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "/path/to/soccer",
      "args": ["-data", "/path/to/data/kaggle"]
    }
  }
}
```

The client translates questions to tool arguments and summarizes the JSON
returned in text content. Try this request over stdin after initialization.

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"matches","arguments":{"team":"Flamengo","opponent":"Fluminense","played":true,"limit":1}}}
```

## Example questions and tool calls

| Question | Tool | Arguments |
|---|---|---|
| When did Flamengo last play Corinthians? | matches | `{"team":"Flamengo","opponent":"Corinthians","played":true,"limit":1}` |
| Which games did Palmeiras play in 2023? | matches | `{"team":"Palmeiras","season":2023}` |
| What were the cup finals? | matches | `{"competition":"Copa do Brasil","stage":"final"}` |
| Which derbies took place in 2023? | matches | `{"derby":true,"season":2023}` |
| Who visited Grêmio in May 2019? | matches | `{"home":"Grêmio","from":"2019-05-01","to":"2019-05-31"}` |
| Where did Santos play away? | matches | `{"away":"Santos"}` |
| What were the biggest wins? | matches | `{"sort":"margin","played":true}` |
| What were the 2018 Libertadores final scores? | matches | `{"competition":"Libertadores","season":2018,"stage":"final"}` |
| Who topped the 2019 league? | standings | `{"competition":"Serie A","season":2019,"limit":1}` |
| Which teams finished bottom four in 2020? | standings | `{"competition":"Serie A","season":2020,"offset":16}` |
| Who scored most in 2023 Série A? | statistics | `{"competition":"Serie A","season":2023,"sort":"goals","limit":1}` |
| How did Corinthians do at home in 2022? | statistics | `{"team":"Corinthians","season":2022,"venue":"home"}` |
| Who has the highest away win rate? | statistics | `{"venue":"away","sort":"rate"}` |
| How many goals per league game? | statistics | `{"competition":"Serie A"}` |
| How did Palmeiras fare against Santos? | statistics | `{"team":"Palmeiras","opponent":"Santos"}` |
| Which competitions did Palmeiras play in? | statistics | `{"team":"Palmeiras","group":"competition"}` |
| How did league scoring change over time? | statistics | `{"competition":"Serie A","group":"season"}` |
| How does Bahia perform home and away? | statistics | `{"team":"Bahia","group":"venue"}` |
| Who are the highest rated Brazilians? | players | `{"nationality":"Brazil"}` |
| What are Neymar's skill ratings? | players | `{"name":"Neymar","details":true}` |
| Which forwards play for Grêmio? | players | `{"club":"Grêmio","position":"forward"}` |
| What are Grêmio's results and FIFA squad? | team_profile | `{"team":"Grêmio"}` |

## Interpreting results

- Pagination defaults to 25 items. Increase offset to see more, with a maximum
  page size of 500. Totals and averages cover the entire selection.
- The in-memory graph connects player rows to teams by normalized club names
  and teams to fixtures by home and away roles. Accent folding, state suffix
  handling and aliases are heuristic. Derby detection uses a curated list.
- The default view merges overlapping sources by competition, season and
  ordered teams. Cup dates must also agree within one day. Preferred scores
  come from the competition files, then historical and extended rows.
  Use source with an exact CSV filename to query one match file independently.
  Times are as supplied and may differ by time zone. Early 2021 fixtures
  from the delayed 2020 season are assigned to 2020.
- Cup finals use round numbers through 2020 and dates of the final two
  legs in the 2021–2023 extended data. Other unlabelled stages remain blank.
  Missing scores count toward fixtures only. Season zero means unknown.
- Standings use three points per win and one per draw. Ties use wins,
  goal difference, goals scored and then team name. Results are calculated
  from available games only. For example, 2023 Série A has 377 games.
  Official sanctions, relegation decisions, shootouts and individual scorers
  cannot be established reliably. Group home records summarize results from
  the home side's perspective with combined goals per game.
- FIFA is a separate snapshot with incomplete club coverage. Empty results
  indicate no matching rows. Player attributes are supplied as CSV strings.
