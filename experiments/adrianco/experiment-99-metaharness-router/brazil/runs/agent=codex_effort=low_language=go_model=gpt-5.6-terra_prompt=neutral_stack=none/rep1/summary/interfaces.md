# Interfaces

## Transport

stdio JSON-RPC 2.0 (MCP). Methods handled: `initialize`, `tools/list`, `tools/call`
(`main.go:462`). Protocol version advertised: `2024-11-05`.

## MCP tools

| Tool | Purpose | Key arguments | Handler |
|------|---------|---------------|---------|
| `search_matches` | Filter matches by team/opponent/competition/season/round/date range | `team`, `opponent`, `competition`, `season`, `round`, `from`, `to`, `limit` | `main.go:408` → `SearchMatches` |
| `team_stats` | W/D/L record and goals for/against for a team | `team`, `home_only`, + match filters | `main.go:410` → `TeamStats` |
| `head_to_head` | Head-to-head W/D/L between two teams | `team_a`, `team_b` | `main.go:412` → `HeadToHead` |
| `search_players` | FIFA player search/filter | `name`, `nationality`, `club`, `position`, `limit` | `main.go:414` → `SearchPlayers` |
| `standings` | Season table computed from match results | `competition`, `season` | `main.go:416` → `Standings` |
| `competition_stats` | Aggregate goals, goals/match, home/draw/away counts | match filters | `main.go:418` → inline |

## Data schema

`Match`: Date, Home, Away, HomeGoals, AwayGoals, Competition, Season, Round, Source
(`main.go:19`). `Player`: Name, Nationality, Overall, Potential, Club, Position, Age
(`main.go:30`). `Database` holds `[]Match` + `[]Player` loaded from `data/kaggle/`
(overridable via `SOCCER_DATA_DIR`).
