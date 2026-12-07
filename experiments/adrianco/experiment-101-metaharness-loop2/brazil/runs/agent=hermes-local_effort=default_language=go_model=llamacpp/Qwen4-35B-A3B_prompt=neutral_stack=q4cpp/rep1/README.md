# Brazilian Soccer MCP Server

A Model Context Protocol (MCP) server that provides a knowledge-graph
interface for Brazilian soccer data, answering natural-language questions
about players, teams, matches and competitions from the provided Kaggle
datasets. Implements `TASK.md` / `brazilian-soccer-mcp-guide.md`.

## What was built

- **MCP server** (`main.go`, `internal/mcp/`): JSON-RPC 2.0 over stdio
  (newline-delimited), MCP protocol `2024-11-05` (negotiates newer client
  versions). Implements `initialize`, `tools/list`, `tools/call`,
  `resources/list`, `prompts/list`, `ping`, and notifications. Diagnostics go
  to stderr; stdout stays protocol-clean.
- **Data store** (`internal/store/`): loads all six CSVs, normalizes team
  names, deduplicates cross-file overlaps, and builds an in-memory knowledge
  graph. Load time ~0.2 s for ~16,900 matches + 18,207 players.

### Tools (10)

| Tool | Purpose |
|------|---------|
| `search_matches` | Fixtures by team/home/away, competition, season, date range, round/stage, finals-only |
| `get_team_record` | W/D/L, goals for/against, win rate — all seasons or filtered, home/away scope |
| `head_to_head` | All meetings between two teams, derby-annotated header, aggregate summary |
| `get_standings` | League tables (Brazilian tie-breakers) or cup stage/final/champion summaries |
| `search_players` | FIFA database by name, nationality, club, position group, minimum rating |
| `get_team_overview` | Cross-file team profile: match record + competitions + FIFA players at the club |
| `get_league_summary` | Goals averages, home win rate, top attacks, best home/away records, biggest wins, team trends |
| `list_competitions` | Data coverage per competition and source file |
| `get_relationships` | Knowledge-graph neighborhood: team → competitions/opponents/players; player → club/teammates |
| `get_derbies` | Matches between traditional rivals (Fla-Flu, Gre-Nal, Clássico dos Milhões, ...) |

### Data pipeline

1. **Parsing** — all files read as UTF-8 (BOM-tolerant); three date formats
   (`YYYY-MM-DD [HH:MM:SS]`, `DD/MM/YYYY`), `NA`/`-` goals become unplayed
   fixtures, float goals (`1.0`) handled.
2. **Team-name normalization** — accent folding (dependency-free table, since
   Go removed `unicode/norm` from stdlib), state-suffix extraction
   (`Palmeiras-SP` → `palmeiras`), full-name aliases (`Sport Club Corinthians
   Paulista` → `corinthians`, `Atlético Mineiro` → `atletico-mg`), and
   population-based resolution of genuinely ambiguous names (three Botafogos,
   two Américas stay separate; bare `Flamengo` merges with `Flamengo-RJ`).
3. **Deduplication** — the sources overlap heavily (2019 alone appears in
   three files). League fixtures dedupe on `(competition, season, home,
   away)`; cup ties on team pair + ±1-day date window (BR-Football dates are
   offset by a day). Real scores beat `NA` placeholders, so postponed
   fixtures missing from one file gain their results from another. Net:
   ~7,000 duplicate rows removed; 2019 Brasileirão resolves to exactly 380
   matches / 20 teams.
4. **Knowledge graph** — nodes for teams, competitions, players and clubs;
   edges `PLAYS_IN` (weighted by matches), `FACED`, `PLAYS_FOR`, linking the
   match data and the FIFA player database.

### Verified against the spec's worked examples

- 2019 Brasileirão: Flamengo champion, 90 pts (28W 6D 4L, 86 GF / 37 GA);
  Santos above Palmeiras on the wins tie-breaker — independently recomputed
  from the raw CSVs.
- Corinthians' 2022 home record merges four NA fixtures with BR-Football
  scores → 19 played, 12W 4D 3L, 24 GF / 11 GA.
- 2019 Libertadores: single-match final, Flamengo 2-1 River Plate.
- 2013 Libertadores: two-legged final (Olimpia vs Atlético-MG) preserved.
- Output formats follow the spec's example answer formats (standings rows,
  `Flamengo vs Fluminense (Fla-Flu derby):` headers, `- Wins: …, Draws: …`
  record lines, `1. Neymar Jr - Overall: 92, Position: LW, Club: …` player
  lines).

## Usage

```sh
go build -o brazilian-soccer-mcp .
./brazilian-soccer-mcp                 # serves MCP on stdin/stdout
./brazilian-soccer-mcp -data path/dir  # datasets live elsewhere (or $BRASIL_SOCCER_DATA)
```

Example MCP client config:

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

## Tests

```sh
go test ./...
```

- `internal/store/normalize_test.go` — accent folding, competition aliases,
  ~55 team-name normalization cases, FIFA-only club resolution.
- `internal/store/data_test.go` — data coverage (all six files, spec row
  counts), 2019 dedup (380/20), 2019 standings, unplayed fixtures,
  cross-file score merging, Libertadores finals (single & two-legged),
  head-to-head, search filters, team records, player queries, knowledge
  graph, league summaries, competition coverage, and the spec's performance
  criteria (< 2 s simple, < 5 s aggregate lookups).
- `internal/mcp/server_test.go` — full JSON-RPC round trips: initialize +
  version negotiation, tools/list, tools/call, unknown method/parse errors,
  silent notifications, isError results.
- `internal/mcp/spec_questions_test.go` — the spec's 25 sample questions
  (success criterion: ≥ 20 answerable) plus its two gherkin scenarios.
- `main_test.go` — builds the real binary and drives it end-to-end over
  stdio.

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