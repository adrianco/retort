# Interfaces

## MCP tools (JSON-RPC `tools/call`)

| Tool | Arguments | Returns | Handler |
|------|-----------|---------|---------|
| search_matches | team, opponent, competition, season, date_from, date_to, limit | text + `{count, matches[]}` | `main.rs:call_tool` → `Store::search_matches` |
| head_to_head | team_a*, team_b*, competition, season, limit | text + `{team_a_wins, team_b_wins, draws, matches[]}` | `Store::head_to_head` |
| team_stats | team*, season, competition | text + W/D/L, goals, points, home/away split | `Store::team_stats` |
| standings | season*, competition, limit | text + ranked table | `Store::standings` |
| search_players | name, nationality, club, position, min_overall, limit | text + `{count, players[]}` | `Store::search_players` |
| biggest_wins | competition, season, limit | text + `{count, matches[]}` | `Store::biggest_wins` |
| competition_stats | competition, season | text + avg goals, home/away win rate | `Store::competition_stats` |
| dataset_info | (none) | per-file row counts + totals | `Store::dataset_info` |
| ask | question* | heuristic NL routing to the above | `main.rs:ask_text` |

(* = required argument.)

## JSON-RPC methods

`initialize`, `ping`, `tools/list`, `tools/call`. Notifications (`notifications/*`) and id-less requests are ignored; unknown methods return `-32601`; parse failures return `-32700`.

## Library API

`Store::load_from_dir(dir)` / `Store::load_default()` build the in-memory store; all query methods above are public on `Store`. Normalisation helpers (`canonical_team`, `fold`, `parse_date`, `team_matches`, `competition_matches`) and data types (`Match`, `Player`, `TeamStats`) are exported from the crate root.

## Data schema (CSV inputs, from `data/kaggle/`)

- Match files: `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `novo_campeonato_brasileiro.csv` — normalised into `Match { date, home_team, away_team, home/away_canonical, home/away_goal, season, competition, round, stage, source }`.
- Player file: `fifa_data.csv` → `Player { id, name, age, nationality, overall, potential, club, position, jersey_number }`.

## CLI

Binary accepts `--data-dir <path>` (or env `BRAZILIAN_SOCCER_DATA_DIR`), defaults to `data/kaggle`. Then serves JSON-RPC on stdio.
