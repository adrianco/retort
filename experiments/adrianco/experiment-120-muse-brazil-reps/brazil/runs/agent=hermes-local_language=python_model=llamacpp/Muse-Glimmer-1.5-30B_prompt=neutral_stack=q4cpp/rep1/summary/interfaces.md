# Interfaces

## MCP tools (stdio JSON-RPC 2.0)

Transport: newline-delimited JSON on stdin/stdout. Methods: `initialize`,
`notifications/initialized`, `ping`, `tools/list`, `tools/call`. 15 tools:

| Tool | Returns | Handler |
|------|---------|---------|
| search_matches | `[match]` | `store.search_matches` |
| head_to_head | `{team_a_wins, team_b_wins, draws, matches_list}` | `store.head_to_head` |
| team_statistics | `{wins, draws, losses, goals_for/against, win_rate}` | `store.team_statistics` |
| standings | `{standings:[{position, points, wins…}]}` | `store.standings` |
| biggest_wins | `[match]` | `store.biggest_wins` |
| competition_statistics | `{total_goals, average_goals_per_match, home_win_rate…}` | `store.competition_statistics` |
| search_players | `[player]` | `store.search_players` |
| top_players | `[player]` | `store.top_players` |
| players_by_club | `[player]` | `store.players_by_club` |
| last_match_between | `match \| null` | `store.last_match_between` |
| competitions_for_team | `{competitions:[{competition, matches}]}` | `store.competitions_for_team` |
| derbies | `[match+derby]` | `store.derbies` |
| compare_seasons | `{season_a, season_b}` | `store.compare_seasons` |
| dataset_summary | `{matches_loaded, players_loaded, files…}` | `store.dataset_summary` |
| ask | `{answer: text}` | `tools.ask` |

## CLI commands

| Command | Description |
|---------|-------------|
| `python -m soccer serve` | Run the MCP stdio server |
| `python -m soccer ask "<question>"` | Natural-language query → formatted text |
| `python -m soccer tool <name> '<json-args>'` | Call a tool directly, print JSON |

Console scripts (pyproject): `brazilian-soccer-mcp` → `mcp_server:main`,
`brazilian-soccer` → `cli:main`.

## Library API

`SoccerStore.from_data_dir()` builds a store from `data/kaggle/`. Query methods
return JSON-serialisable dicts/lists. `Match`/`Player` are frozen dataclasses.

## Data schema (in-memory, loaded from CSV)

- **Match**: date, home_team, away_team, home_goals, away_goals, season,
  competition, round, stage, home_state, away_state, stadium, source, extras.
- **Player**: id, name, age, nationality, overall, potential, club, position,
  jersey_number, height, weight, raw.

Sources: `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`,
`Libertadores_Matches.csv`, `novo_campeonato_brasileiro.csv`,
`BR-Football-Dataset.csv`, `fifa_data.csv` (18,207 players).
