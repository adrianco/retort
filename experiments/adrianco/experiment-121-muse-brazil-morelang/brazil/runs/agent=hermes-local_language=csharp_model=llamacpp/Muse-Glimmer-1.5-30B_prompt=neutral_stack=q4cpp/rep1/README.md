# Brazilian Soccer MCP with spec and basic data sets

## Implementation (C#, .NET 11)

Stdio MCP server (JSON-RPC, no NuGet runtime dependencies) plus a query library and xUnit tests:

- `src/BrazilianSoccer.McpServer` — MCP server: `initialize`, `ping`, `tools/list`, `tools/call` with tools `ask`, `search_matches`, `head_to_head`, `team_statistics`, `standings`, `search_players`, `top_players`, `biggest_wins`, `competition_stats`, `list_competitions`, `data_sources`. Data dir: `BRAZILIAN_SOCCER_DATA` env var, else walks up from cwd to `data/kaggle`.
- `src/BrazilianSoccer.Core` — CSV parsing (quoted fields, UTF-8 BOM), team-name normalization (accents, `-SP` state suffixes, `Athletico-PR`/`Atletico Paranaense` aliases), multi-format date parsing, match/player queries, standings calculated from results, and a natural-language `ask` router.
- `tests/BrazilianSoccer.Tests` — 30 GWT-style tests against the real datasets (normalization, head-to-head, standings, players, natural language).

Overlapping sources (the same Brasileirão fixture appears in up to three files, with dates sometimes shifted by one day) are de-duplicated on season + normalized teams + score + competition family, so e.g. the 2019 standings come out as Flamengo 90 pts (28W, 6D, 4L).

Run: `dotnet run --project src/BrazilianSoccer.McpServer` · Test: `dotnet test BrazilianSoccer.slnx`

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
