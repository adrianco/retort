package query

// BDD scenario tests mirroring the Testing Approach section of TASK.md:
//
//	Feature: Match Queries
//
//	Scenario: Find matches between two teams
//	  Given the match data is loaded
//	  When I search for matches between "Flamengo" and "Fluminense"
//	  Then I should receive a list of matches
//	  And each match should have date, scores, and competition
//
//	Scenario: Get team statistics
//	  Given the match data is loaded
//	  When I request statistics for "Palmeiras" in season "2023"
//	  Then I should receive wins, losses, draws, and goals

import "testing"

func TestBDDScenarioFindMatchesBetweenTwoTeams(t *testing.T) {
	e := eng(t)

	// Given the match data is loaded — the package-level engine in TestMain.
	if len(e.Store().MatchesAll()) == 0 {
		t.Fatal("match data not loaded")
	}

	// When I search for matches between "Flamengo" and "Fluminense"
	res, err := e.HeadToHead(H2HParams{
		TeamA: "Flamengo",
		TeamB: "Fluminense",
		Limit: 500,
	})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}

	// Then I should receive a list of matches
	if res.Total == 0 || len(res.Matches) == 0 {
		t.Fatalf("no matches found between Flamengo and Fluminense (Total=%d)", res.Total)
	}

	// And each match should have date, scores, and competition
	for _, m := range res.Matches {
		if m.Date == "" {
			t.Errorf("match without date: %+v", m)
		}
		if m.HomeTeam == "" || m.AwayTeam == "" {
			t.Errorf("match without teams: %+v", m)
		}
		if m.Competition == "" {
			t.Errorf("match without competition: %+v", m)
		}
		if m.Score == "" {
			t.Errorf("match without score: %+v", m)
		}
	}

	// The Fla-Flu derby is one of the most-played rivalries in the data
	// (77 meetings across the files). A handful means name matching broke.
	if res.Total < 50 {
		t.Errorf("only %d Fla-Flu matches found; expected dozens", res.Total)
	}
	if res.Summary.Total != res.Total {
		t.Errorf("summary total %d != match list total %d", res.Summary.Total, res.Total)
	}
	t.Logf("Fla-Flu: %d matches, summary %+v", res.Total, res.Summary)
}

func TestBDDScenarioGetTeamStatistics(t *testing.T) {
	e := eng(t)

	// When I request statistics for "Palmeiras" in season "2023"
	res, err := e.TeamStats(TeamStatsParams{Team: "Palmeiras", Season: 2023})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}

	// Then I should receive wins, losses, draws, and goals
	if res.Matches == 0 {
		t.Fatalf("no matches found for Palmeiras in 2023: %+v (note: %s)", res, res.Note)
	}
	if res.Wins < 0 || res.Draws < 0 || res.Losses < 0 {
		t.Errorf("negative record: %dW %dD %dL", res.Wins, res.Draws, res.Losses)
	}
	if res.Wins+res.Draws+res.Losses != res.Matches {
		t.Errorf("W+D+L (%d) != matches (%d)", res.Wins+res.Draws+res.Losses, res.Matches)
	}
	if res.GoalsFor < 0 || res.GoalsAgainst < 0 {
		t.Errorf("negative goals: %d-%d", res.GoalsFor, res.GoalsAgainst)
	}
	if res.WinRate <= 0 || res.WinRate > 100 {
		t.Errorf("win rate out of range: %.1f", res.WinRate)
	}
	if len(res.BySeason) == 0 || res.BySeason[0].Season != 2023 {
		t.Errorf("by-season breakdown missing 2023: %+v", res.BySeason)
	}
	t.Logf("Palmeiras 2023: %d matches, %dW %dD %dL, %d GF / %d GA (scope: %s)",
		res.Matches, res.Wins, res.Draws, res.Losses, res.GoalsFor, res.GoalsAgainst, res.Scope)
}
