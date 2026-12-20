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

## Running the TypeScript server

Use Node 22 or newer. Run `npm ci`, `npm run build` and `npm test` in this directory.
Configure an MCP host with the absolute path to the compiled server.

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "node",
      "args": ["/absolute/path/to/dist/server.js"]
    }
  }
}
```

The host's LLM translates questions into MCP calls and interprets the JSON text results.
The server runs offline over stdio. In memory, matches link two normalized club keys
(h and a) to a season and competition. FIFA club names use the same normalization.
Use limit (1–100, default 20) and offset to page through results. Totals cover every page.

| Question | Tool | Arguments |
|---|---|---|
| When was the latest Fla-Flu? | matches | `{"team":"Flamengo","opponent":"Fluminense","limit":1}` |
| Who won more of their meetings? | statistics | `{"team":"Flamengo","opponent":"Fluminense"}` |
| Which derbies took place in 2023? | matches | `{"derby":true,"season":2023}` |
| Where did Palmeiras play away in 2023? | matches | `{"team":"Palmeiras","season":2023,"venue":"away"}` |
| What happened in March 2003? | matches | `{"from":"01/03/2003","to":"31/03/2003"}` |
| What were the Brazilian Cup finals? | matches | `{"competition":"Copa do Brasil","stage":"final"}` |
| Who played in the 2018 Libertadores quarterfinals? | matches | `{"competition":"Libertadores","season":2018,"stage":"quarterfinals"}` |
| Which matches had the largest margins? | matches | `{"sort":"margin"}` |
| How many corners were in the latest recorded game? | matches | `{"source":"extended","limit":1}` |
| Who led the 2019 Brasileirão? | statistics | `{"competition":"Brasileirão","season":2019}` |
| Which teams finished bottom four in 2020? | statistics | `{"competition":"Serie A","season":2020,"offset":16}` |
| Who scored most in 2023 Serie A? | statistics | `{"competition":"Serie A","season":2023,"sort":"goals"}` |
| What was Corinthians' 2022 home record? | statistics | `{"team":"Corinthians","season":2022,"venue":"home"}` |
| Who has the best away win rate? | statistics | `{"venue":"away","sort":"winRate"}` |
| What is the league goals per game average? | statistics | `{"competition":"Serie A"}` |
| How did Santos perform home and away? | statistics | `{"team":"Santos","group":"venue"}` |
| Which competitions did Palmeiras play in? | statistics | `{"team":"Palmeiras","group":"competition"}` |
| Compare Grêmio in 2018 and 2019 | statistics | `{"team":"Grêmio","from":"2018-01-01","to":"2019-12-31","group":"season"}` |
| Who are the top Brazilians? | players | `{"nationality":"Brazil"}` |
| What are Neymar's skills? | players | `{"name":"Neymar","attributes":true}` |
| Which forwards played for Grêmio in FIFA? | players | `{"club":"Grêmio","position":"forward"}` |

## Interpreting results

- Source filters league, history, cup, libertadores and extended query individual CSVs.
  Default searches merge Serie A by ordered team pair and season from 2012 onward,
  and other fixtures by ordered pair, date and competition. League and cup files take
  precedence, with historical or extended rows supplying missing scores. Name variants
  and date discrepancies can still affect counts. The Brasília FC vs CA Taguatinga
  outlier on January 30, 2016 is available only through the extended source.
- Extended seasons use calendar years except early 2021 through March 7,
  assigned to 2020. The undated Libertadores final is assigned to 2022 from file order.
  Cup finals use round 6 in 2012, 7 in 2016 and 8 otherwise. Extended rows lack rounds.
- Standings reflect recorded scores only. Check games played before inferring titles
  or relegation. The 2023 feed is incomplete. Statistics grouped without a team
  count both sides in group records unless venue is specified. Overall totals
  count each fixture once. Derby coverage is a curated list.
- FIFA is a historical snapshot with gaps including Flamengo and Palmeiras.
  Use a player's Club as the team argument to matches. The files contain no
  player appearances or goal events to establish individual top scorers.
