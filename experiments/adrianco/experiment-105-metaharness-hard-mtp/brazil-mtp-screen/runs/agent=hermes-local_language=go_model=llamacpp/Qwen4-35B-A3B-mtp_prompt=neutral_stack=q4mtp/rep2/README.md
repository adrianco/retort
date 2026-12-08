# Brazilian Soccer MCP Server

An MCP (Model Context Protocol) server that exposes a knowledge-graph interface
over Brazilian soccer data, so an LLM can answer natural-language questions
about players, teams, matches and competitions. Implemented per the
specification in `TASK.md` (identical to `brazilian-soccer-mcp-guide.md`).

- Language: Go (1.25+), stdio transport
- MCP SDK: `github.com/modelcontextprotocol/go-sdk` v1.7.0
- Data: all six CSVs in `data/kaggle/` are loaded into memory at startup
  (23,954 matches, 18,207 players, 388 canonical teams, seasons 2003–2023)
- Use case: demo / non-commercial

## Build, run, test

```bash
go build -o brazilian-soccer-mcp .   # build
./brazilian-soccer-mcp -check        # load datasets and print a summary, then exit
./brazilian-soccer-mcp               # serve MCP over stdio
./brazilian-soccer-mcp -data DIR     # point at a different data directory
go test ./...                        # unit + integration tests (uses real CSVs)
```

The server speaks MCP over stdio (JSON-RPC 2.0). Connect it to any MCP client;
`dataset_info` is the best first call — it summarises what the data can answer.

Example client config (Claude Desktop / any stdio MCP client):

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/brazilian-soccer-mcp",
      "args": ["-data", "/absolute/path/to/data/kaggle"]
    }
  }
}
```

## Tools (15)

| Tool | Purpose |
|------|---------|
| `dataset_info` | Files, record counts, seasons, competitions, data-quality caveats |
| `list_competitions` | Brasileirão Série A/B/C, Copa do Brasil, Libertadores: counts, seasons, sources, stages |
| `list_teams` | Canonical team names, name variants/states seen, match counts |
| `search_matches` | Matches by team (home/away/either), competition, season, date range, source, round, derby |
| `head_to_head` | Every match between two teams plus a W/D/L and goals summary |
| `team_stats` | Record, goals, win rate, home/away split, by competition/season, recent form |
| `league_standings` | League table calculated from results (3 pts/win); answers "who won season X?" |
| `cup_summary` | Knockout structure per season: phases, final, champion when determinable |
| `competition_stats` | Averages, win rates, biggest wins, top scorers (team level), best home/away records |
| `compare_seasons` | Side-by-side league comparison of two seasons |
| `derby_matches` | Matches between traditional rivals (Fla-Flu, Grenal, Choque-Rei, ...) |
| `list_rivalries` | The rivalries the server knows, with match counts |
| `search_players` | FIFA database by name, nationality, club, position, age, rating |
| `player_details` | Full attribute record for one player |
| `club_profile` | Cross-file overview: FIFA players at a club + match record and recent matches |

Every tool returns both a human-readable text block and structured JSON
content, so an LLM can quote it directly or process it programmatically.

## How it works

```
main.go                 CLI (-data, -check), stdio transport
internal/textutil/      accent folding, team-name normalisation, date parsing
internal/store/         CSV loading into an immutable in-memory store with indexes
internal/query/         the question-answering engine (matches, stats, players, rivalries)
internal/mcpserver/     MCP tool registration + text formatting
```

The store loads once at startup (~0 s for all six files) and answers every
query from memory with indexes keyed by normalised team name, competition,
season and source — simple lookups are sub-millisecond, far inside the
spec's 2 s / 5 s budgets.

### Team-name normalisation

The six files spell club names differently (`Palmeiras-SP`, `Palmeiras`,
`Sociedade Esportiva Palmeiras`, accented vs unaccented, `Atlético-MG` vs
`Atletico Mineiro` vs `Atletico-GO` vs `Atletico-PR`). Names are folded
(accent-stripped, lower-cased), state suffixes are recognised, and known
aliases map to a canonical base. Family names are disambiguated: the three
different "Atlético" clubs never contaminate each other's records, while the
ambiguous short name `Atletico` deliberately matches the whole family.
Queries accept any spelling the datasets use, plus accents in either
direction (`Grêmio`, `Gremio`, `GREMIO` all work).

### Honesty about the data

The server never invents answers:

- 100 rows have missing/impaired scores (`NA`/`-`): they are kept, flagged,
  excluded from goal statistics, and reported as `?`.
- `Brasileirao_Matches.csv` and `novo_campeonato_brasileiro.csv` cover the
  same seasons but contain **completely disjoint** match records — they are
  kept as independent sources, never merged or deduplicated against each
  other. Aggregates state which files they draw from.
- The FIFA player dataset covers only 14 Brazilian clubs (no Flamengo,
  Palmeiras, São Paulo or Corinthians). `club_profile`/`search_players`
  say so explicitly instead of returning fabricated rosters.
- Individual goalscorers are not in any file, so top-scorer questions are
  answered at team level (most goals scored) with a note explaining the gap.
- Top scorers / relegation / promotion rules are not in the data; standings
  show the calculated table and the champion, nothing more.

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

## Testing

```bash
go test ./...        # all packages
go test ./internal/query/ -run TestBDD -v   # the spec's Gherkin scenarios
```

Tests run against the real CSVs (skipped automatically if `data/kaggle` is
absent) and cover: accent folding and name normalisation, all six loaders and
impaired-row handling, the spec's verified examples (2019 Brasileirão
standings — Flamengo 90 pts, Santos ahead of Palmeiras on wins; Copa do
Brasil 2018 champion Cruzeiro on aggregate; Libertadores 2018; Fla-Flu 77
matches; Corinthians 2022 home record), rivalry resolution, player search
including honest not-found cases, schema descriptions on every tool, and an
end-to-end in-memory MCP client/server exchange.