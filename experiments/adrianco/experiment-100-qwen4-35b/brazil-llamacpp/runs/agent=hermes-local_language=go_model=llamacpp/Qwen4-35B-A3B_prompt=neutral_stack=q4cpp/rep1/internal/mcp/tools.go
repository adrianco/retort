package mcp

import (
	"fmt"
	"strings"
	"time"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/query"
)

// ToolDef is one entry of the tools/list response.
type ToolDef struct {
	Name        string         `json:"name"`
	Description string         `json:"description"`
	InputSchema map[string]any `json:"inputSchema"`
}

func schema(props map[string]any, required ...string) map[string]any {
	s := map[string]any{"type": "object", "properties": props}
	if len(required) > 0 {
		r := make([]any, 0, len(required))
		for _, x := range required {
			r = append(r, x)
		}
		s["required"] = r
	}
	return s
}

func strProp(description string) map[string]any {
	return map[string]any{"type": "string", "description": description}
}

func intProp(description string) map[string]any {
	return map[string]any{"type": "integer", "description": description}
}

var commonFilters = map[string]any{
	"competition": strProp("Competition name, e.g. \"Brasileirao\", \"Copa do Brasil\", \"Libertadores\", \"Serie A\". Matched loosely."),
	"season":      intProp("Season year, e.g. 2019. Omit for all seasons."),
	"source":      strProp("Restrict to one CSV source file, e.g. \"Brasileirao_Matches.csv\" or \"novo_campeonato_brasileiro.csv\". Useful to avoid double-counting overlapping seasons."),
}

func withCommon(props map[string]any) map[string]any {
	for k, v := range commonFilters {
		props[k] = v
	}
	return props
}

// ToolDefinitions returns every tool exposed by the server.
func ToolDefinitions() []ToolDef {
	searchProps := map[string]any{
		"team":      strProp("Team name, lenient: \"Palmeiras\" matches \"Palmeiras-SP\"."),
		"opponent":  strProp("Opponent name (used together with team)."),
		"date_from": strProp("Inclusive start date, YYYY-MM-DD."),
		"date_to":   strProp("Inclusive end date, YYYY-MM-DD."),
		"limit":     intProp("Maximum number of matches to return (default 100)."),
	}
	withCommon(searchProps)

	playerProps := map[string]any{
		"name":        strProp("Player name substring, e.g. \"Neymar\"."),
		"nationality": strProp("Nationality, e.g. \"Brazil\"."),
		"club":        strProp("Club name, lenient, e.g. \"Flamengo\"."),
		"position":    strProp("FIFA position code (\"ST\", \"GK\") or group (\"forward\", \"goalkeeper\", \"defender\", \"midfielder\")."),
		"min_overall": intProp("Minimum overall rating."),
		"sort_by":     strProp("Sort by \"overall\" (default), \"potential\", \"name\" or \"age\"."),
		"limit":       intProp("Maximum players to return (default 20)."),
	}

	return []ToolDef{
		{
			Name:        "search_matches",
			Description: "Search matches by team, opponent, competition, season, date range or source dataset. Returns date, teams, score, round/stage and competition for each match.",
			InputSchema: schema(searchProps),
		},
		{
			Name:        "head_to_head",
			Description: "All matches between two teams plus the aggregate record (wins, draws, goals) from team_a's perspective.",
			InputSchema: schema(withCommon(map[string]any{
				"team_a": strProp("First team."),
				"team_b": strProp("Second team."),
			}), "team_a", "team_b"),
		},
		{
			Name:        "team_stats",
			Description: "Win/draw/loss record, goals for/against and win rate for one team, optionally restricted to home or away matches, a competition and a season.",
			InputSchema: schema(withCommon(map[string]any{
				"team":  strProp("Team name."),
				"venue": strProp("\"home\", \"away\" or \"all\" (default)."),
			}), "team"),
		},
		{
			Name:        "standings",
			Description: "League table calculated from match results for a competition and season (3 points win, 1 draw), sorted by points, goal difference, goals for.",
			InputSchema: schema(withCommon(map[string]any{
				"competition": strProp("Competition name."),
				"season":      intProp("Season year (required in practice)."),
			}), "season"),
		},
		{
			Name:        "league_stats",
			Description: "Aggregate statistics for a competition: matches played, total and average goals per match, home/away win rates.",
			InputSchema: schema(withCommon(map[string]any{})),
		},
		{
			Name:        "biggest_wins",
			Description: "Matches with the largest victory margins in the dataset.",
			InputSchema: schema(withCommon(map[string]any{
				"limit": intProp("Maximum matches to return (default 10)."),
			})),
		},
		{
			Name:        "search_players",
			Description: "Search the FIFA player database by name, nationality, club, position or ratings.",
			InputSchema: schema(playerProps),
		},
		{
			Name:        "get_player",
			Description: "Look up a player by name; returns the top matches by overall rating.",
			InputSchema: schema(map[string]any{
				"name": strProp("Player name, e.g. \"Gabriel Barbosa\"."),
			}, "name"),
		},
		{
			Name:        "list_teams",
			Description: "List teams present in the match data with their match counts.",
			InputSchema: schema(withCommon(map[string]any{})),
		},
		{
			Name:        "list_competitions",
			Description: "List all competitions in the data with match counts and season ranges.",
			InputSchema: schema(map[string]any{}),
		},
	}
}

// ToolExists reports whether name is a known tool.
func ToolExists(name string) bool {
	for _, t := range ToolDefinitions() {
		if t.Name == name {
			return true
		}
	}
	return false
}

// MatchView is the JSON-friendly projection of a match returned by tools.
type MatchView struct {
	Date        string `json:"date"`
	Competition string `json:"competition"`
	Season      int    `json:"season"`
	HomeTeam    string `json:"home_team"`
	AwayTeam    string `json:"away_team"`
	HomeGoals   int    `json:"home_goals"`
	AwayGoals   int    `json:"away_goals"`
	Round       string `json:"round,omitempty"`
	Stage       string `json:"stage,omitempty"`
	Source      string `json:"source"`
}

func matchViews(ms []model.Match) []MatchView {
	out := make([]MatchView, 0, len(ms))
	for _, m := range ms {
		out = append(out, MatchView{
			Date:        formatDate(m.Date),
			Competition: m.Competition,
			Season:      m.Season,
			HomeTeam:    m.HomeTeam,
			AwayTeam:    m.AwayTeam,
			HomeGoals:   m.HomeGoals,
			AwayGoals:   m.AwayGoals,
			Round:       m.Round,
			Stage:       m.Stage,
			Source:      m.Source,
		})
	}
	return out
}

func formatDate(t time.Time) string {
	if t.IsZero() {
		return ""
	}
	return t.Format("2006-01-02")
}

func (s *Server) callTool(name string, args map[string]any) (any, error) {
	if args == nil {
		args = map[string]any{}
	}
	switch name {
	case "search_matches":
		f := s.filterFrom(args)
		f.Team = argStr(args, "team")
		f.Opponent = argStr(args, "opponent")
		if l := argInt(args, "limit"); l > 0 {
			f.Limit = l
		} else {
			f.Limit = 100
		}
		return matchViews(s.q.SearchMatches(f)), nil

	case "head_to_head":
		teamA := argStr(args, "team_a")
		teamB := argStr(args, "team_b")
		if teamA == "" || teamB == "" {
			return nil, fmt.Errorf("team_a and team_b are required")
		}
		h := s.q.HeadToHead(teamA, teamB, s.filterFrom(args))
		return map[string]any{
			"team_a":       h.TeamA,
			"team_b":       h.TeamB,
			"total":        h.Total,
			"team_a_wins":  h.TeamAWins,
			"draws":        h.Draws,
			"team_b_wins":  h.TeamBWins,
			"team_a_goals": h.TeamAGoals,
			"team_b_goals": h.TeamBGoals,
			"matches":      matchViews(h.Matches),
		}, nil

	case "team_stats":
		team := argStr(args, "team")
		if team == "" {
			return nil, fmt.Errorf("team is required")
		}
		f := query.TeamStatsFilter{
			Competition: argStr(args, "competition"),
			Source:      argStr(args, "source"),
			Season:      argInt(args, "season"),
			Venue:       argStr(args, "venue"),
		}
		return s.q.TeamStats(team, f), nil

	case "standings":
		return s.q.Standings(argStr(args, "competition"), argInt(args, "season"), argStr(args, "source")), nil

	case "league_stats":
		return s.q.LeagueStats(argStr(args, "competition"), argInt(args, "season"), argStr(args, "source")), nil

	case "biggest_wins":
		limit := argInt(args, "limit")
		if limit <= 0 {
			limit = 10
		}
		return matchViews(s.q.BiggestWins(argStr(args, "competition"), argInt(args, "season"), argStr(args, "source"), limit)), nil

	case "search_players":
		f := query.PlayerFilter{
			Name:         argStr(args, "name"),
			Nationality:  argStr(args, "nationality"),
			Club:         argStr(args, "club"),
			Position:     argStr(args, "position"),
			MinOverall:   argInt(args, "min_overall"),
			MinPotential: argInt(args, "min_potential"),
			SortBy:       argStr(args, "sort_by"),
		}
		if l := argInt(args, "limit"); l > 0 {
			f.Limit = l
		}
		return s.q.SearchPlayers(f), nil

	case "get_player":
		name := argStr(args, "name")
		if name == "" {
			return nil, fmt.Errorf("name is required")
		}
		return s.q.GetPlayer(name), nil

	case "list_teams":
		return s.q.ListTeams(argStr(args, "competition"), argInt(args, "season"), argStr(args, "source")), nil

	case "list_competitions":
		return s.q.ListCompetitions(), nil

	default:
		return nil, fmt.Errorf("unknown tool: %s", name)
	}
}

func (s *Server) filterFrom(args map[string]any) query.MatchFilter {
	f := query.MatchFilter{
		Competition: argStr(args, "competition"),
		Source:      argStr(args, "source"),
		Season:      argInt(args, "season"),
	}
	f.DateFrom = argDate(args, "date_from")
	f.DateTo = argDate(args, "date_to")
	return f
}

func argStr(args map[string]any, key string) string {
	v, ok := args[key]
	if !ok {
		return ""
	}
	switch x := v.(type) {
	case string:
		return strings.TrimSpace(x)
	case fmt.Stringer:
		return strings.TrimSpace(x.String())
	default:
		return strings.TrimSpace(fmt.Sprint(x))
	}
}

func argInt(args map[string]any, key string) int {
	v, ok := args[key]
	if !ok {
		return 0
	}
	switch x := v.(type) {
	case float64:
		return int(x)
	case int:
		return x
	case string:
		var n int
		if _, err := fmt.Sscanf(strings.TrimSpace(x), "%d", &n); err != nil {
			return 0
		}
		return n
	}
	return 0
}

func argDate(args map[string]any, key string) *time.Time {
	s := argStr(args, key)
	if s == "" {
		return nil
	}
	for _, layout := range []string{"2006-01-02", "2006-01-02 15:04:05", time.RFC3339} {
		if t, err := time.Parse(layout, s); err == nil {
			return &t
		}
	}
	return nil
}
