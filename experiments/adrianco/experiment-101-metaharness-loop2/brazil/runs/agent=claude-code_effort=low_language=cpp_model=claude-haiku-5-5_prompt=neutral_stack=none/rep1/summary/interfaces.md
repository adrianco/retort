# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Description | Handler |
|--------|-------------|---------|
| initialize | Returns protocolVersion, `tools` capability, serverInfo (`brazilian-soccer-mcp` 1.0.0) | `mcp_server.cpp:handle_message` |
| ping | Empty result | `mcp_server.cpp:handle_message` |
| tools/list | Advertises the 8 tools below | `tools.cpp:tool_definitions` |
| tools/call | Invokes a tool, returns `{content:[{type:text}], isError}` | `tools.cpp:call_tool` |
| notifications/* | Accepted and ignored (no response) | `mcp_server.cpp:handle_message` |

## MCP tools

| Tool | Returns | Key arguments |
|------|---------|---------------|
| `ask` | Formatted text answer to a plain-English question | `question` (required) |
| `search_matches` | Matches, newest first | `team`, `opponent`, `venue`, `competition`, `season`, `from_date`, `to_date`, `finals_only`, `same_state_derby`, `limit` |
| `team_stats` | W/D/L, goals, win rate | `team` (required), `competition`, `season`, `venue` |
| `head_to_head` | H2H record + most recent meeting + match list | `team_a`, `team_b` (required), `competition`, `season`, `limit` |
| `standings` | League table (3/1/0 points) computed from matches | `season` (required), `competition` (Serie A/B/C), `limit` |
| `match_statistics` | `goals_per_match` \| `biggest_wins` \| `best_home` \| `best_away` \| `season_comparison` | `statistic` (required), `competition`, `season`, `seasons`, `limit` |
| `search_players` | FIFA players, highest overall first | `name`, `nationality`, `club`, `position` (code or group), `min_overall`, `limit` |
| `dataset_info` | Loaded files, row counts, team/season coverage | (none) |

## CLI

| Invocation | Effect |
|------------|--------|
| `brazilian_soccer_mcp` | Serve MCP over stdio |
| `brazilian_soccer_mcp --ask "QUESTION"` | Print a one-shot answer |
| `brazilian_soccer_mcp --info` | Print dataset summary |
| `--data-dir DIR` | Override data dir (default `$SOCCER_DATA_DIR` or `./data/kaggle`) |

## Data schema (in-memory, loaded from CSV)

- `Match`: source, competition, date, season, stage, is_final, home/away (`TeamRef` base+state), home_goals, away_goals.
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey_number, preferred_foot, value_eur, height, weight.
- Cross-file dedup: same competition + home/away bases within ±1 day counted once.
