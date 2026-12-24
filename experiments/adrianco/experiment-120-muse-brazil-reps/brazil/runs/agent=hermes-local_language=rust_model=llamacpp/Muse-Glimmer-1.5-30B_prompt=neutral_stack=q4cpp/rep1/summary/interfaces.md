# Interfaces

## MCP / JSON-RPC methods (stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion, capabilities.tools, serverInfo | `main.rs:handle` |
| ping | `{}` | `main.rs:handle` |
| tools/list | array of 11 tool definitions with inputSchema | `main.rs:tools_list` |
| tools/call | `{content:[{type:text,...}], structuredContent?}` (errors as `isError`) | `main.rs:call_tool` |

## Tools exposed via tools/call

| Tool | Purpose | Backing fn |
|------|---------|-----------|
| find_matches | matches by team/opponent/competition/season/date range/home-away/limit | `Dataset::find_matches` |
| head_to_head | H2H record + match list between two teams (deduped) | `Dataset::head_to_head` |
| team_stats | W/D/L + goals for/against, season/competition/home/away filters | `Dataset::team_stats` |
| standings | season standings computed from match results (deduped) | `Dataset::standings` |
| search_players | players by name/nationality/club/position/min_overall | `Dataset::search_players` |
| top_players | highest-rated players by nationality/club | `Dataset::search_players` |
| competitions_for_team | competitions a team appears in | `Dataset::competitions_for_team` |
| biggest_wins | largest victories, optional competition | `Dataset::biggest_wins` |
| averages | goals/match, home-win rate, draw rate | `Dataset::averages` |
| dataset_info | loaded match/player/source counts | `Dataset::info_json` |
| ask | natural-language router over the TASK.md sample questions | `Dataset::ask` |

## Library API

Public types `Dataset`, `Match`, `Player`, `TeamStats`, `Query`, `PlayerQuery`; free functions `competition_key`, `competition_display`, `format_team_stats`, `format_standings`, `format_players`; `Dataset::load_dir` / `from_contents` loaders.

## Data schema (in-memory)

- `Match`: date, home/away (+ normalized), home_goal/away_goal, season, competition(+key), round, stage, venue, source.
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey.
- Source CSVs: Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset, novo_campeonato_brasileiro (matches); fifa_data (players). Data dir via `$DATA_DIR` (default `data/kaggle`).
