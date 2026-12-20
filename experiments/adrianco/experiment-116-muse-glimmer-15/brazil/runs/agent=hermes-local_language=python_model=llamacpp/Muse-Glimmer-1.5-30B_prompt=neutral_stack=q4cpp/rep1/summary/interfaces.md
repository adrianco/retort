# Interfaces

## MCP tools (`server.py`)

| Tool | Purpose |
|------|---------|
| `dataset_info` | Per-file load counts, competitions, seasons, team count |
| `search_matches_tool` | Matches by team / home / away / competition / season / date range |
| `head_to_head_tool` | H2H record + recent matches between two teams |
| `team_statistics` | W/D/L, goals, win rate for a team (optional home/away) |
| `get_standings` | League table computed from match results |
| `biggest_wins_tool` | Largest-margin victories |
| `competition_statistics` | Avg goals/match + home/away/draw rates |
| `best_records_tool` | Best home/away win rates (min-match threshold) |
| `most_goals_teams` | Top scoring teams in a competition+season |
| `last_match_tool` | Most recent meeting of two teams |
| `derby_matches` | Matches between traditional rival pairs |
| `competitions_for_team_tool` | Competitions + seasons a team appears in |
| `search_players_tool` | FIFA players by name / nationality / club / position group |
| `top_players_tool` | Highest-rated players (filterable) |
| `players_by_club_tool` | Players at a club |
| `ask_question` | Natural-language router over the above |

## MCP resources / prompt

- `soccer://info` — dataset summary (JSON)
- `soccer://teams` — canonical team keys (JSON)
- `soccer_question` (prompt) — guides a client to answer a soccer question with the tools

## CLI

- `python -m soccer [--data-dir DIR] ask "<question>"` — routes through `answer_question`

## Data schema (dataclasses)

- `Match`: date, home/away (+ keys), home_goal/away_goal, season, competition, source, round, stage, stadium, home_state/away_state, extra; props `total_goals`, `margin`, `winner()`
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey_number, height, weight, skills
