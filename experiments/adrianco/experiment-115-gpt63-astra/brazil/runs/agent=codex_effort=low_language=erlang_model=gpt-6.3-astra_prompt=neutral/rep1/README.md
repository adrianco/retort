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

## Run the Erlang server

Use Erlang/OTP 27 or newer with the built-in JSON module and EUnit.
Run `make test` to compile and run the dataset scenarios and a UTF-8 stdio
handshake test. Run `make` to compile alone. For interactive testing run
`make -s run` and send one JSON-RPC object per line.

For an MCP host, replace the example path with this directory after building.
The host's LLM selects the tools and translates their JSON results into natural
language. The server runs offline and needs no API key.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "erl",
      "args": ["-noshell", "-eval", "ok = file:set_cwd(\"/absolute/path/to/project\").", "-s", "soccer_mcp", "start", "-s", "init", "stop"]
    }
  }
}
```

Example requests after initialization

```jsonl
{"jsonrpc":"2.0","id":1,"method":"tools/list"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"matches","arguments":{"team":"Flamengo","opponent":"Corinthians","limit":1}}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"records","arguments":{"competition":"Brasileirão","season":2019}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"club","arguments":{"team":"Santos","season":2019,"limit":3}}}
```

## Query guide

- `matches` returns fixtures, including unknown scores as null. Use ISO dates
  for inclusive bounds. Use stage names such as `round of 16`, `quarterfinals`,
  `semifinals` and `final` to reconstruct Libertadores knockout legs.
  The derby filter covers selected rivalries in Rio, São Paulo, Porto Alegre,
  Belo Horizonte, Salvador, Fortaleza, Curitiba and Recife.
- `records` awards three points per win and one per draw. Ties on points
  use wins, goal difference and goals scored. For the 2020 league relegation
  places use Serie A with season 2020, offset 16 and limit 4. For head-to-head
  counts pass team and opponent. Rates are fractions, and min_matches can
  exclude small samples. Cup records do not decide knockout winners.
- `summary` includes fixture counts and excludes unscored rows from averages.
  Use seasons [2018, 2019] and group season to compare years.
- `players` returns FIFA attributes in rating order. `club` links that snapshot
  to records and fixtures by normalized club. The FIFA file lacks some clubs
  including Flamengo. Empty results mean no matching data. The match files
  have no individual goal scorers.
- List results include total and items. Advance offset by limit (default 20,
  maximum 200). The club tool pages each list separately.

## Coverage and assumptions

The source filter accepts league (Brasileirao), history (novo_campeonato),
cup (Brazilian Cup), lib (Libertadores) and extended (BR-Football).
Combined mode uses the 2012–22 Serie A schedule, joins on season and
ordered team pair, and supplements missing scores and statistics. Other
competitions match ordered pairs within one calendar day to allow for
kickoff time differences. Original names are retained alongside normalized
keys. Aliases and date matching are heuristic and may merge or miss clubs.
Early 2021 fixtures include pandemic-delayed 2020 games. Cup final filters
use the season's last completed round for 2012–20 and the six final leg
dates in the extended feed for 2021–23.

Tables reflect available results only. The 2023 Serie A feed contains 377
games, including 37 for Palmeiras. Avoid inferring an official champion from
an incomplete table. Administrative adjustments and penalty shootouts are
outside the calculation.
