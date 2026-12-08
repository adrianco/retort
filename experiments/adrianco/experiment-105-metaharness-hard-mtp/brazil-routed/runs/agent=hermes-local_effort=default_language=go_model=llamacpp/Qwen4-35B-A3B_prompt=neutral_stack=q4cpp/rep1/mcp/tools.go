package mcp

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/query"
	"encoding/json"
	"fmt"
	"strings"
)

// ToolNames lists the tools this server exposes (for tests and docs).
func ToolNames() []string {
	names := make([]string, 0, len(toolDefs))
	for _, t := range toolDefs {
		names = append(names, t.Name)
	}
	return names
}

var toolDefs = []ToolDef{
	{
		Name:        "list_competitions",
		Description: "List every competition in the dataset (Brasileirão Série A, Copa do Brasil, Copa Libertadores, and the extended dataset's Série A/B/C) with source files, seasons covered, match counts and format (league or knockout). Start here to discover what can be queried.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{},"additionalProperties":false}`),
	},
	{
		Name:        "list_teams",
		Description: "List canonical team names ranked by matches played. Team names are normalized across files (accents, state suffixes like -SP/-RJ, club aliases), so the names returned here match what search tools expect. Optionally restrict to one competition.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"competition":{"type":"string","description":"Optional competition id or name (e.g. \"brasileirao\", \"Copa do Brasil\")"},"limit":{"type":"integer","description":"Max teams to return (default 50, max 500)"}},"additionalProperties":false}`),
	},
	{
		Name:        "search_matches",
		Description: "Find matches across all five match files (deduplicated). Filter by team (either side), home/away team, competition, season, date range, cup round, Libertadores stage, or derbies only. Team queries accept any name variant (\"Palmeiras\", \"Palmeiras-SP\", \"Palmeiras - SP\" all match). Copa do Brasil rounds are numbered 1-8 with round 8 = the two-legged final. Returns each match with date, score, competition, round/stage and source file.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"team":{"type":"string","description":"Team involved on either side"},"home_team":{"type":"string","description":"Home team"},"away_team":{"type":"string","description":"Away team"},"competition":{"type":"string","description":"Competition id or name"},"season":{"type":"integer","description":"Season year, e.g. 2019"},"date_from":{"type":"string","description":"Inclusive start date (YYYY-MM-DD or DD/MM/YYYY)"},"date_to":{"type":"string","description":"Inclusive end date"},"round":{"type":"string","description":"Cup/league round; \"8\" = Copa do Brasil final"},"stage":{"type":"string","description":"Libertadores stage, e.g. \"final\", \"group stage\""},"derby_only":{"type":"boolean","description":"Only traditional-rivalry fixtures (Fla-Flu, Grenal, Clássico Mineiro)"},"order":{"type":"string","enum":["asc","desc"],"description":"Chronological order (default asc)"},"limit":{"type":"integer","description":"Max matches to return (default 50, max 1000)"}},"additionalProperties":false}`),
	},
	{
		Name:        "head_to_head",
		Description: "Compare two teams head-to-head: every match between them (chronological), the win/draw/loss tally, goals scored, and the most recent meeting. Answers questions like \"When did Flamengo last play Corinthians?\" or \"Compare Palmeiras and Santos\".",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"team_a":{"type":"string","description":"First team"},"team_b":{"type":"string","description":"Second team"},"competition":{"type":"string","description":"Optional competition filter"},"season":{"type":"integer","description":"Optional season filter"}},"required":["team_a","team_b"],"additionalProperties":false}`),
	},
	{
		Name:        "team_stats",
		Description: "Win/draw/loss record, goals for/against, win rate, home/away split, per-competition breakdown and recent form for one team. Optionally narrow to a competition, season, and home/away scope. Answers \"What is Corinthians' home record in 2022?\".",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"team":{"type":"string","description":"Team name (any variant)"},"competition":{"type":"string","description":"Optional competition filter"},"season":{"type":"integer","description":"Optional season filter"},"scope":{"type":"string","enum":["all","home","away"],"description":"Record scope (default all)"}},"required":["team"],"additionalProperties":false}`),
	},
	{
		Name:        "standings",
		Description: "Calculate the league table for a league competition and season (points = 3 per win, sorted by points, wins, goal difference, goals for) — e.g. \"Who won the 2019 Brasileirão?\". For knockout competitions (Copa do Brasil, Libertadores) returns a round-by-round summary including the final and its aggregate score. Note: the datasets carry no official title metadata; the champion is computed from match results.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"competition":{"type":"string","description":"Competition id or name, e.g. \"brasileirao\""},"season":{"type":"integer","description":"Season year (required), e.g. 2019"},"source":{"type":"string","description":"Optional: restrict to one source file"}},"required":["competition","season"],"additionalProperties":false}`),
	},
	{
		Name:        "search_players",
		Description: "Search the FIFA player database (18k players) by name substring, nationality, club, position code (ST, GK, CAM...) or position group (gk/def/mid/att), with overall/potential rating range filters and sorting. Club queries are normalized (\"Grêmio\", \"Gremio\" match). Note: the FIFA snapshot only covers some Brazilian clubs — Flamengo, Palmeiras, São Paulo and Corinthians are NOT in the player data; the tool says so honestly and lists the clubs that are present.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"name":{"type":"string","description":"Player name substring"},"nationality":{"type":"string","description":"Nationality substring, e.g. \"Brazil\""},"club":{"type":"string","description":"Club name (any variant)"},"position":{"type":"string","description":"Exact FIFA position code, e.g. \"ST\""},"position_group":{"type":"string","enum":["gk","def","mid","att"],"description":"Position group"},"min_overall":{"type":"integer"},"max_overall":{"type":"integer"},"sort_by":{"type":"string","enum":["overall","potential","name","age","club"],"description":"Sort key (default overall)"},"limit":{"type":"integer","description":"Max players (default 25, max 200)"}},"additionalProperties":false}`),
	},
	{
		Name:        "get_player",
		Description: "Full record for one player (by exact FIFA ID or name): rating, potential, club (linked to match data when the club also appears in the match files), position, physical attributes, key skills. Answers \"Who is Neymar Jr?\".",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"name_or_id":{"type":"string","description":"Player name or numeric FIFA ID"}},"required":["name_or_id"],"additionalProperties":false}`),
	},
	{
		Name:        "competition_stats",
		Description: "Aggregate statistics for one competition (optionally one season): matches, total and average goals per match, home/draw/away win rates, top scoring teams, best home and away records, and the biggest win. Answers \"What's the average goals per match in the Brasileirão?\" and \"Which team scored the most goals in Serie A 2023?\".",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"competition":{"type":"string","description":"Competition id or name"},"season":{"type":"integer","description":"Optional season; omit for all seasons"}},"required":["competition"],"additionalProperties":false}`),
	},
	{
		Name:        "biggest_wins",
		Description: "The largest winning margins in the dataset (or one competition), sorted by goal difference then total goals. Answers \"Show me the biggest wins\".",
		InputSchema: json.RawMessage(`{"type":"object","properties":{"competition":{"type":"string","description":"Optional competition filter"},"limit":{"type":"integer","description":"How many wins (default 10, max 100)"}},"additionalProperties":false}`),
	},
	{
		Name:        "graph_summary",
		Description: "Knowledge-graph summary: node and edge counts (teams, players, matches, competitions, seasons; HOME_TEAM, AWAY_TEAM, IN_COMPETITION, IN_SEASON, PLAYS_FOR, PLAYED_AGAINST) plus dataset coverage, deduplication and data-quality notes for all six CSV files.",
		InputSchema: json.RawMessage(`{"type":"object","properties":{},"additionalProperties":false}`),
	},
}

// resources lists the static resources the server exposes.
var resources = []resourceDef{
	{
		URI:         "brasilsoccer://datasets",
		Name:        "Dataset overview",
		Description: "What the six provided CSV files contain, how they are normalized and deduplicated, and known data limitations.",
		MimeType:    "text/plain",
	},
	{
		URI:         "brasilsoccer://competitions",
		Name:        "Competitions",
		Description: "Every competition with sources, seasons and match counts.",
		MimeType:    "text/plain",
	},
	{
		URI:         "brasilsoccer://teams",
		Name:        "Top teams",
		Description: "The 100 most-active canonical teams by matches played.",
		MimeType:    "text/plain",
	},
}

// CallTool executes one tool and returns its text result. isError is true
// when the tool ran but reported a problem (unknown team, empty result with
// guidance, bad argument); err is non-nil only for protocol-level failures
// (unknown tool name).
func (s *Server) CallTool(name string, arguments map[string]any) (text string, isError bool, err error) {
	if arguments == nil {
		arguments = map[string]any{}
	}
	switch name {
	case "list_competitions":
		res := s.Engine.ListCompetitions()
		return res.Text(), false, nil

	case "list_teams":
		comp := getString(arguments, "competition")
		limit := getInt(arguments, "limit", 50)
		res, err := s.Engine.ListTeams(comp, limit)
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "search_matches":
		f := query.MatchFilter{
			Team:        getString(arguments, "team"),
			HomeTeam:    getString(arguments, "home_team"),
			AwayTeam:    getString(arguments, "away_team"),
			Competition: getString(arguments, "competition"),
			Season:      getInt(arguments, "season", 0),
			DateFrom:    getString(arguments, "date_from"),
			DateTo:      getString(arguments, "date_to"),
			Round:       getString(arguments, "round"),
			Stage:       getString(arguments, "stage"),
			DerbyOnly:   getBool(arguments, "derby_only"),
			Order:       getString(arguments, "order"),
			Limit:       getInt(arguments, "limit", 50),
		}
		res, err := s.Engine.SearchMatches(f)
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "head_to_head":
		teamA := getString(arguments, "team_a")
		teamB := getString(arguments, "team_b")
		if teamA == "" || teamB == "" {
			return "head_to_head requires team_a and team_b", true, nil
		}
		res, err := s.Engine.HeadToHead(teamA, teamB, getString(arguments, "competition"), getInt(arguments, "season", 0))
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "team_stats":
		team := getString(arguments, "team")
		if team == "" {
			return "team_stats requires a team", true, nil
		}
		res, err := s.Engine.TeamStats(team, getString(arguments, "competition"), getInt(arguments, "season", 0), getString(arguments, "scope"))
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "standings":
		comp := getString(arguments, "competition")
		season := getInt(arguments, "season", 0)
		if comp == "" {
			return "standings requires a competition", true, nil
		}
		if season <= 0 {
			return "standings requires a season (e.g. \"season\": 2019)", true, nil
		}
		res, err := s.Engine.Standings(comp, season, getString(arguments, "source"))
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "search_players":
		f := query.PlayerFilter{
			Name:          getString(arguments, "name"),
			Nationality:   getString(arguments, "nationality"),
			Club:          getString(arguments, "club"),
			Position:      getString(arguments, "position"),
			PositionGroup: getString(arguments, "position_group"),
			MinOverall:    getInt(arguments, "min_overall", 0),
			MaxOverall:    getInt(arguments, "max_overall", 0),
			SortBy:        getString(arguments, "sort_by"),
			Limit:         getInt(arguments, "limit", 25),
		}
		res, err := s.Engine.SearchPlayers(f)
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "get_player":
		q := getString(arguments, "name_or_id")
		if q == "" {
			return "get_player requires name_or_id", true, nil
		}
		res, err := s.Engine.GetPlayer(q)
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "competition_stats":
		comp := getString(arguments, "competition")
		if comp == "" {
			return "competition_stats requires a competition", true, nil
		}
		res, err := s.Engine.CompetitionStats(comp, getInt(arguments, "season", 0))
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "biggest_wins":
		res, err := s.Engine.BiggestWins(getString(arguments, "competition"), getInt(arguments, "limit", 10))
		if err != nil {
			return err.Error(), true, nil
		}
		return res.Text(), false, nil

	case "graph_summary":
		return s.Engine.GraphSummaryText(), false, nil

	default:
		return "", false, fmt.Errorf("unknown tool %q", name)
	}
}

// resourceText renders one resource URI.
func (s *Server) resourceText(uri string) (string, error) {
	switch uri {
	case "brasilsoccer://datasets":
		return s.Engine.DatasetInfoText(), nil
	case "brasilsoccer://competitions":
		return s.Engine.ListCompetitions().Text(), nil
	case "brasilsoccer://teams":
		res, err := s.Engine.ListTeams("", 100)
		if err != nil {
			return "", err
		}
		return res.Text(), nil
	default:
		return "", fmt.Errorf("unknown resource %q", uri)
	}
}

// getString reads a string argument, tolerating numbers and nulls.
func getString(args map[string]any, key string) string {
	v, ok := args[key]
	if !ok || v == nil {
		return ""
	}
	switch t := v.(type) {
	case string:
		return strings.TrimSpace(t)
	case float64:
		return strings.TrimSpace(formatNumber(t))
	default:
		return strings.TrimSpace(fmt.Sprint(t))
	}
}

// getInt reads an integer argument; JSON numbers arrive as float64.
func getInt(args map[string]any, key string, def int) int {
	v, ok := args[key]
	if !ok || v == nil {
		return def
	}
	switch t := v.(type) {
	case float64:
		return int(t)
	case int:
		return t
	case string:
		var n int
		if _, err := fmt.Sscanf(strings.TrimSpace(t), "%d", &n); err == nil {
			return n
		}
		return def
	default:
		return def
	}
}

// getBool reads a boolean argument (also accepts "true"/"false" strings).
func getBool(args map[string]any, key string) bool {
	v, ok := args[key]
	if !ok || v == nil {
		return false
	}
	switch t := v.(type) {
	case bool:
		return t
	case string:
		return strings.EqualFold(strings.TrimSpace(t), "true") || strings.EqualFold(strings.TrimSpace(t), "1")
	default:
		return false
	}
}

func formatNumber(f float64) string {
	if f == float64(int64(f)) {
		return fmt.Sprintf("%d", int64(f))
	}
	return fmt.Sprintf("%g", f)
}

// competitionIDsForDocs is used in the server instructions.
func competitionIDsForDocs(e *query.Engine) string {
	ids := make([]string, 0, 6)
	for _, c := range []string{dataset.CompBrasileirao, dataset.CompCopaBrasil, dataset.CompLibertadores, dataset.CompSerieA, dataset.CompSerieB, dataset.CompSerieC} {
		if _, ok := e.DS.Competitions[c]; ok {
			ids = append(ids, c)
		}
	}
	return strings.Join(ids, ", ")
}
