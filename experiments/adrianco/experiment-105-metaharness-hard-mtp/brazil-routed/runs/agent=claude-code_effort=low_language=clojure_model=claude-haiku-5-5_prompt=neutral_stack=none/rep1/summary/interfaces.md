# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion, capabilities, serverInfo | `mcp.clj:handle-message` |
| ping | `{}` | `mcp.clj:handle-message` |
| tools/list | `{:tools [...]}` | `mcp.clj:handle-message` → `tools/tool-list` |
| tools/call | tool text result (`:isError` on bad args) | `mcp.clj:handle-message` → `tools/call-tool` |

Notifications (no `id`) and client responses receive no reply. Parse errors return JSON-RPC -32700; unknown method -32601; bad params -32602; internal error -32603.

## MCP tools (advertised by tools/list)

| Tool | Purpose | Key args |
|------|---------|----------|
| search_matches | Find matches by team/opponent/venue/competition/season/date range/stage | team, opponent, venue, competition, season, date_from, date_to, stage, limit |
| team_record | W/D/L + goals for/against for one team | team (req), competition, season, venue |
| head_to_head | Head-to-head record between two teams + recent matches | team_a (req), team_b (req), competition, season |
| standings | League table computed from matches (3/1/0 pts) | season (req), competition |
| league_stats | Aggregate stats: avg goals/match, home/draw/away %, biggest wins | season, competition |
| compare_seasons | Compare two seasons (team record or league stats) | season_a (req), season_b (req), team, competition, venue |
| search_players | FIFA players by name/nationality/club/position/min overall | name, nationality, club, position, min_overall, limit |

## Data schema (in-memory dataset)

`{:matches [match ...] :players [player ...] :sources {file row-count}}`

- **match**: `{:competition :date :season :round :home :away :home-goals :away-goals :source}` where `:home`/`:away` are parsed teams `{:base :state}`.
- **player**: `{:id :name :age :nationality :overall :potential :club :position :jersey :value :wage :foot}`.

## CLI

`clojure -M:run [data-dir]` — data dir defaults to `$SOCCER_DATA_DIR` then `data/kaggle`.
