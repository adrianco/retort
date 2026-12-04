# Interfaces

## Transport

Newline-delimited JSON-RPC 2.0 over stdin/stdout (MCP stdio transport). Methods:
`initialize`, `ping`, `tools/list`, `tools/call`. Messages without an `id` (notifications)
receive no response. Protocol version advertised: `2024-11-05`.

## MCP tools (`tools/call`)

| Tool | Purpose | Required args | Key optional args |
|------|---------|---------------|-------------------|
| `search_matches` | Find matches by team/opponent/venue/competition/season/date range, newest first | — | team, opponent, venue, competition, season, date_from, date_to, limit |
| `team_record` | W/D/L, goals for/against, win rate for one team | team | venue, competition, season, date_from, date_to |
| `head_to_head` | Head-to-head record between two teams + recent meetings | team_a, team_b | competition, season, date_from, date_to, limit |
| `standings` | League table for a season computed from match results (3/1/0 pts) | season | competition (default Brasileirão Série A) |
| `league_stats` | Aggregate stats: match count, avg goals, home/draw/away rates, biggest wins | — | competition, season, date_from, date_to |
| `rank_teams` | Rank teams by wins/win_rate/home_win_rate/away_win_rate/goals_for/goal_difference | metric | competition, season, date range, min_matches, limit |
| `search_players` | FIFA player search by name/nationality/club/position/min_overall | — | name, nationality, club, position, min_overall, limit |
| `player_club_summary` | Player count + avg overall per club, optionally per nationality | — | nationality, limit |
| `resolve_team` | Show which dataset team key(s) a name resolves to | name | — |

## Library API (crate `brazilian_soccer_mcp`)

- `data::Dataset` — loaded knowledge base: `matches`, `players`, `reports`; `load_dir()`, `from_parts()`, `resolve_team()`, `team_name()`, `team_keys()`.
- `query::` — `find_matches`, `team_record`, `head_to_head`, `standings`, `league_stats`, `rank_teams`, `search_players`, `club_summary`; types `MatchFilter`, `PlayerFilter`, `Scope`, `Venue`, `Metric`, `Record`.
- `dates::Date` — `parse()`, `new()`, `to_iso()`, `day_number()`.
- `teams::` — `parse_team()`, `fold_text()`, `TeamName`.
- `mcp::{Server, serve}`.

## Data schema (in-memory)

- `Match`: date, competition, season, round?, home/away (display), home_key/away_key (folded), home_goals, away_goals.
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey_number?, height, weight, value, preferred_foot.

## Data sources (loaded from `data/kaggle/`)

Five match files — `Brasileirao_Matches.csv` (Série A), `Brazilian_Cup_Matches.csv` (Copa do Brasil),
`Libertadores_Matches.csv` (Copa Libertadores), `BR-Football-Dataset.csv` (tournament-tagged),
`novo_campeonato_brasileiro.csv` (historical Série A 2003–2019, DD/MM/YYYY dates) — merged and
de-duplicated. One player file — `fifa_data.csv`.

## CLI

`brazilian-soccer-mcp [--data-dir <path>]` (also honours `$BRAZIL_SOCCER_DATA_DIR`; default `data/kaggle`).
