# Interfaces

## HTTP routes

(none) — this is an MCP server speaking JSON-RPC 2.0 over stdio, not HTTP.

## CLI commands

The single binary `brazilian-soccer-mcp` with flags:

| Flag | Effect | Handler |
|------|--------|---------|
| (no flag) | Serve MCP over stdio | `main.go:main` → `mcpserver.New().Run` |
| `-data DIR` | Use DIR as the `data/kaggle` directory (else auto-detect walking up from cwd) | `main.go:resolveDataDir` |
| `-check` | Load datasets, print a summary, exit (no MCP traffic) | `main.go:main` |
| `-version` | Print server name + version and exit | `main.go:main` |

## MCP tools (library API over stdio)

Registered in `internal/mcpserver/tools.go:registerTools`; each maps to a `query.Engine` method.

| Tool | Key inputs | Returns | Engine method |
|------|-----------|---------|---------------|
| `dataset_info` | (none) | files, counts, seasons, caveats | `DatasetInfo` |
| `list_competitions` | (none) | competitions with match counts, seasons, sources, stages | `ListCompetitions` |
| `list_teams` | competition, season, limit | canonical team names + variants/states | `ListTeams` |
| `search_matches` | team / home_team / away_team, competition, season, date_from, date_to, source, round, rivalry, limit | match list (date, score, competition), most recent first | `SearchMatches` |
| `head_to_head` | team_a, team_b, competition, season, source, limit | match list + W/D/L and goals summary | `HeadToHead` |
| `team_stats` | team, competition, season, venue, source | record, home/away split, per-competition/season breakdown, form | `TeamStats` |
| `league_standings` | competition, season | computed league table (3 pts/win), champion | `Standings` |
| `cup_summary` | competition, season | knockout phases, final fixtures, champion when determinable | `CupSummary` |
| `competition_stats` | competition, season, source | avg goals, win rates, biggest wins, top teams, best home/away | `CompetitionStats` |
| `compare_seasons` | competition, season_a, season_b | per-season match counts, goals, win rates, champion, top teams | `CompareSeasons` |
| `derby_matches` | rivalry, season, team, limit | matches between traditional rivals | `DerbyMatches` |
| `list_rivalries` | (none) | tracked derbies with match counts | `ListRivalries` |
| `search_players` | name, nationality, club, position, min/max_overall, min/max_age, sort_by, order, limit | ranked FIFA player list | `SearchPlayers` |
| `player_details` | name or id | full attribute/skill record | `PlayerDetails` |
| `club_profile` | club | FIFA players at club joined with the club's match record | `ClubProfile` |

Each handler returns both human-readable MCP text (via `internal/mcpserver/format.go`) and a typed structured result value (e.g. `query.SearchMatchesResult`, `query.H2HResult`).

## Data schema (in-memory, loaded from CSV)

`store.Match`: id, source, competition (canonical ID), date + raw/season, home/away team (raw + normalized base/keys/state), home/away goals (`-1` + `GoalsValid=false` when unparseable), round, stage, venue, note, optional `*MatchStats` (corners/attacks/shots/half-time result, from BR-Football only).

`store.Player`: id, name, age, nationality (+ folded key), overall, potential, club (+ folded key), position (+ group), physical/contract fields, and a `Skills` map of ~34 FIFA attributes.

Competitions are canonical IDs — `Brasileirao`, `Brasileirao Serie B`, `Brasileirao Serie C`, `Copa do Brasil`, `Libertadores` — with accented display names in `store.CompetitionDisplay`.

Six source CSVs: `Brasileirao_Matches.csv`, `novo_campeonato_brasileiro.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `fifa_data.csv`.
