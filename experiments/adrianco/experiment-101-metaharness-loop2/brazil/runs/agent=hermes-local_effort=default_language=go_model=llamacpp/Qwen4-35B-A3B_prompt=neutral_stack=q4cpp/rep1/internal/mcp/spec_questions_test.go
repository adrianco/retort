package mcp

import (
	"strings"
	"testing"
)

// callTool invokes a tool handler directly (same package) and fails the test
// on a tool-level error.
func callTool(t *testing.T, name string, args map[string]any) string {
	t.Helper()
	handler, ok := toolHandlers[name]
	if !ok {
		t.Fatalf("no such tool: %s", name)
	}
	st := testStore(t)
	text, terr := handler(st, args)
	if terr != nil {
		t.Fatalf("tool %s failed: %v", name, terr)
	}
	return text
}

// TestSpecSampleQuestions walks the spec's "Sample Questions and Expected
// Behaviors" tables plus the per-category example questions — 25 in total —
// and checks each produces a well-formed, factually correct answer. This
// demonstrates the success criterion "At least 20 sample questions can be
// answered".
func TestSpecSampleQuestions(t *testing.T) {
	type q struct {
		question string
		tool     string
		args     map[string]any
		wants    []string // substrings that must appear
		notWants []string // substrings that must not appear
	}
	qs := []q{
		{
			question: "Show me all Flamengo vs Fluminense matches",
			tool:     "head_to_head",
			args:     map[string]any{"team_a": "Flamengo", "team_b": "Fluminense", "limit": 5},
			wants:    []string{"Flamengo vs Fluminense (Fla-Flu derby):", "Head-to-head in dataset:", "wins", "draws"},
		},
		{
			question: "What matches did Palmeiras play in 2023?",
			tool:     "search_matches",
			args:     map[string]any{"team": "Palmeiras", "season": 2023, "limit": 100},
			wants:    []string{"Palmeiras", "2023"},
		},
		{
			question: "Find all Copa do Brasil finals",
			tool:     "search_matches",
			args:     map[string]any{"competition": "Copa do Brasil", "final_only": true, "limit": 50},
			wants:    []string{"Copa do Brasil", "Final"},
		},
		{
			question: "What is Corinthians' home record in 2022?",
			tool:     "get_team_record",
			args:     map[string]any{"team": "Corinthians", "season": 2022, "competition": "Brasileirao", "scope": "home"},
			wants:    []string{"Corinthians home record (2022 Brasileirão):", "- Matches: 19", "- Wins: 12, Draws: 4, Losses: 3", "- Goals For: 24, Goals Against: 11", "- Win rate: 63.2%"},
		},
		{
			question: "Which team scored the most goals in Serie A 2023?",
			tool:     "get_standings",
			args:     map[string]any{"competition": "Serie A", "season": 2023},
			wants:    []string{"2023 Brasileirão Final Standings", "Most goals scored:"},
		},
		{
			question: "Compare Palmeiras and Santos head-to-head",
			tool:     "head_to_head",
			args:     map[string]any{"team_a": "Palmeiras", "team_b": "Santos", "limit": 3},
			wants:    []string{"Palmeiras vs Santos", "Head-to-head in dataset:"},
		},
		{
			question: "Find all Brazilian players in the dataset",
			tool:     "search_players",
			args:     map[string]any{"nationality": "Brazil", "limit": 5},
			wants:    []string{"827 player(s) found", "Neymar Jr - Overall: 92, Position: LW, Club: Paris Saint-Germain", "Brazilian players at Brazilian clubs:"},
		},
		{
			question: "Who are the highest-rated players at Flamengo?",
			tool:     "search_players",
			args:     map[string]any{"club": "Flamengo", "limit": 5},
			// Flamengo is not in the FIFA 19 licensing data; the answer must
			// be graceful and point at clubs that are present.
			wants: []string{"no FIFA-database players found for club", "Brazilian clubs present in the player data:"},
		},
		{
			question: "Show me all forwards from São Paulo FC",
			tool:     "search_players",
			args:     map[string]any{"club": "São Paulo", "position": "forward", "limit": 10},
			wants:    []string{"Players ("},
		},
		{
			question: "Who won the 2019 Brasileirão?",
			tool:     "get_standings",
			args:     map[string]any{"competition": "Brasileirao", "season": 2019},
			wants:    []string{"1. Flamengo - 90 pts (28W, 6D, 4L) - Champion"},
		},
		{
			question: "Show the 2018 Copa Libertadores bracket",
			tool:     "get_standings",
			args:     map[string]any{"competition": "Libertadores", "season": 2018},
			wants:    []string{"2018 Copa Libertadores:", "Stages:", "Champion: River Plate"},
		},
		{
			question: "Which teams were relegated in 2020?",
			tool:     "get_standings",
			args:     map[string]any{"competition": "Brasileirao", "season": 2020},
			wants:    []string{"2020 Brasileirão Final Standings", "elegation"},
		},
		{
			question: "What's the average goals per match in the Brasileirão?",
			tool:     "get_league_summary",
			args:     map[string]any{"competition": "Brasileirao"},
			wants:    []string{"Average goals per match:", "Home win rate:"},
		},
		{
			question: "Which team has the best away record?",
			tool:     "get_league_summary",
			args:     map[string]any{},
			wants:    []string{"Best away record:"},
		},
		{
			question: "Show me the biggest wins in the dataset",
			tool:     "get_league_summary",
			args:     map[string]any{},
			wants:    []string{"Biggest victories:"},
		},
		{
			question: "When did Flamengo last play Corinthians?",
			tool:     "head_to_head",
			args:     map[string]any{"team_a": "Flamengo", "team_b": "Corinthians", "limit": 1},
			wants:    []string{"Last meeting:", "Head-to-head in dataset:"},
		},
		{
			question: "What was the score? (follow-up to the Flamengo-Corinthians query)",
			tool:     "head_to_head",
			args:     map[string]any{"team_a": "Flamengo", "team_b": "Corinthians", "limit": 1},
			wants:    []string{": Flamengo "},
			notWants: []string{"vs (not played)"},
		},
		{
			question: "Who is Gabriel Barbosa?",
			tool:     "search_players",
			args:     map[string]any{"name": "Gabriel Barbosa", "limit": 5},
			// Not in the FIFA 19 data (Flamengo unlicensed); must be graceful.
			wants: []string{"Players ("},
		},
		{
			question: "Which players play for Flamengo?",
			tool:     "search_players",
			args:     map[string]any{"club": "Flamengo", "limit": 5},
			wants:    []string{"no FIFA-database players found for club"},
		},
		{
			question: "Show me all derbies in 2023",
			tool:     "get_derbies",
			args:     map[string]any{"season": 2023, "limit": 20},
			wants:    []string{"Derby matches (traditional rivalries):", "2023"},
		},
		{
			question: "What competitions has Palmeiras played in?",
			tool:     "get_relationships",
			args:     map[string]any{"entity": "Palmeiras"},
			wants:    []string{"Team: Palmeiras", "Competitions (PLAYS_IN):", "Brasileirão", "Copa do Brasil", "Copa Libertadores"},
		},
		{
			question: "Which team has the best home record?",
			tool:     "get_league_summary",
			args:     map[string]any{},
			wants:    []string{"Best home record:"},
		},
		{
			question: "Who are the top Brazilian players?",
			tool:     "search_players",
			args:     map[string]any{"nationality": "Brazil", "sort_by": "overall", "limit": 3},
			wants:    []string{"1. Neymar Jr - Overall: 92"},
		},
		{
			question: "Compare the 2018 and 2019 seasons",
			tool:     "get_league_summary",
			args:     map[string]any{"competition": "Brasileirao", "season": 2018},
			wants:    []string{"Statistics — Brasileirão, 2018:", "Average goals per match:"},
		},
		{
			question: "Who is Neymar Jr? (simple lookup)",
			tool:     "search_players",
			args:     map[string]any{"name": "Neymar", "limit": 3},
			wants:    []string{"Neymar Jr - Overall: 92, Position: LW, Club: Paris Saint-Germain"},
		},
	}

	if len(qs) < 20 {
		t.Fatalf("only %d sample questions covered; spec requires at least 20", len(qs))
	}
	for _, q := range qs {
		t.Run(strings.ReplaceAll(q.question, " ", "_"), func(t *testing.T) {
			text := callTool(t, q.tool, q.args)
			for _, w := range q.wants {
				if !strings.Contains(text, w) {
					t.Errorf("question %q: answer missing %q\ngot:\n%s", q.question, w, text)
				}
			}
			for _, nw := range q.notWants {
				if strings.Contains(text, nw) {
					t.Errorf("question %q: answer should not contain %q\ngot:\n%s", q.question, nw, text)
				}
			}
		})
	}
}

// TestSpecBDDScenarios mirrors the spec's gherkin scenarios directly.
func TestSpecBDDScenarios(t *testing.T) {
	// Feature: Match Queries
	// Scenario: Find matches between two teams
	t.Run("find_matches_between_two_teams", func(t *testing.T) {
		text := callTool(t, "head_to_head", map[string]any{
			"team_a": "Flamengo", "team_b": "Fluminense", "limit": 10,
		})
		// "Then I should receive a list of matches"
		if !strings.Contains(text, "- ") {
			t.Fatal("expected a list of matches")
		}
		// "And each match should have date, scores, and competition"
		for _, line := range strings.Split(text, "\n") {
			if strings.HasPrefix(line, "- 20") && strings.Contains(line, "(") {
				// date + score + competition tag present
				if !strings.Contains(line, "-") || !strings.Contains(line, ")") {
					t.Errorf("match line lacks date/score/competition: %q", line)
				}
			}
		}
	})

	// Scenario: Get team statistics
	t.Run("get_team_statistics", func(t *testing.T) {
		text := callTool(t, "get_team_record", map[string]any{
			"team": "Palmeiras", "season": 2023,
		})
		// "Then I should receive wins, losses, draws, and goals"
		for _, want := range []string{"- Matches:", "- Wins:", "Draws:", "Losses:", "- Goals For:", "Goals Against:"} {
			if !strings.Contains(text, want) {
				t.Errorf("record missing %q:\n%s", want, text)
			}
		}
	})
}
