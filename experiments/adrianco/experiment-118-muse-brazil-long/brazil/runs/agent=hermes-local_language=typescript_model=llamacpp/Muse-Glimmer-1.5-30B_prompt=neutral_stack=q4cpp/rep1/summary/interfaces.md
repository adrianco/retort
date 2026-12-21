# Interfaces

## MCP tools (registered in `src/server.ts`)

| Tool | Inputs | Returns | Backing call |
|------|--------|---------|--------------|
| `ask` | question: string | NL answer (text) | `format.ts:answerQuestion` |
| `search_matches` | team?, opponent?, competition?, season?, from?, to?, limit? | formatted match list | `store.ts:searchMatches` |
| `head_to_head` | team_a, team_b, competition?, season? | H2H record + match list | `store.ts:headToHead` |
| `last_match` | team_a, team_b | most recent meeting | `store.ts:lastMatchBetween` |
| `team_stats` | team, competition?, season?, venue? | W/D/L, goals for/against, points, win rate | `store.ts:teamStats` |
| `standings` | competition, season | calculated league table | `store.ts:standings` |
| `search_players` | name?, nationality?, club?, position?, position_group?, min_overall?, limit? | player list with ratings | `store.ts:searchPlayers` |
| `biggest_wins` | competition?, season?, limit? | largest-margin victories | `store.ts:biggestWins` |
| `competition_stats` | competition?, season? | matches, goals, avg goals, home/away win rates (JSON) | `store.ts:competitionStats` |
| `dataset_info` | (none) | counts of matches/players/sources/teams | inline in `server.ts` |

Transport: `StdioServerTransport` (stdio). Server identity: `brazilian-soccer` v1.0.0.

## Data schema (`src/loaders.ts`)

`Match`: date, homeTeam/homeKey, awayTeam/awayKey, homeGoal, awayGoal, competition, season, round, stage, source, plus BR-Football extras (corners/attack/shots, stadium).

`Player`: id, name, age, nationality, overall, potential, club, position, jerseyNumber, height, weight, preferredFoot.

## Data sources

Loads 6 CSVs from `data/kaggle/`: `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `novo_campeonato_brasileiro.csv`, `fifa_data.csv`.

## CLI commands

`(none)` — the only executable is the MCP stdio server (`src/index.ts`). `DATA_DIR` env var overrides the data directory.
