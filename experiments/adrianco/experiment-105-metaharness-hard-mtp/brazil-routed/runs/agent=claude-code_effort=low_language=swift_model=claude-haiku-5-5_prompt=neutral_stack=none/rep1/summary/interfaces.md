# Interfaces

## HTTP routes

(none) — this is an MCP stdio server, not an HTTP service.

## CLI commands

| Invocation | Flags / args | Description |
|------------|--------------|-------------|
| `brazilian-soccer-mcp [dataDir]` | positional data dir, else `$SOCCER_DATA_DIR`, else `./data/kaggle` | Loads CSVs then serves MCP over stdin/stdout (logs to stderr) |

## MCP tools (`tools/call`)

| Tool | Key arguments | Returns |
|------|---------------|---------|
| `search_matches` | team, opponent, venue(home/away/any), competition, season, from, to, finals_only, limit | Matches, most recent first |
| `team_record` | team*, venue, competition, season, from, to | W/D/L record, goals for/against, win rate |
| `team_rankings` | metric(win_rate/wins/points/goals/gd), venue, competition, season, min_played, limit | Ranked team list |
| `head_to_head` | team_a*, team_b*, competition, season, limit | H2H W/D/L, goals, recent meetings |
| `standings` | season*, competition | League table computed from results (3/1/0 pts) |
| `league_statistics` | competition, season, from, to | Avg goals/match, home/draw/away rates, biggest wins |
| `search_players` | name, nationality, club, position, min_overall, limit | FIFA players sorted by overall |
| `brazilian_players_by_club` | limit | Brazilian players at Brazilian clubs, grouped by club |

(* = required argument)

## Data schema

In-memory, loaded from `data/kaggle/`:
- `Match`: date (ISO), season, competition, round, home/away `TeamIdentity`, homeGoals, awayGoals.
- `Player`: name, overall, potential, position, club, nationality, age.

Sources: `Brasileirao_Matches.csv`, `novo_campeonato_brasileiro.csv`, `BR-Football-Dataset.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `fifa_data.csv`.
