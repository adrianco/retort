// Package integration contains end-to-end tests that load the real Kaggle
// datasets from data/kaggle and exercise the query layer the same way the
// MCP server does.
//
// BDD feature coverage (Given the datasets are loaded / When ... / Then ...):
//
//	Feature: Match Queries
//	  Scenario: Find matches between two teams        -> TestFlamengoVsFluminense
//	  Scenario: Find matches by season and competition -> TestSeasonAndCompetitionFilters
//	Feature: Team Queries
//	  Scenario: Get team statistics                    -> TestPalmeiras2019TeamStats
//	  Scenario: Head-to-head comparison                -> TestHeadToHeadRecordConsistency
//	Feature: Competition Queries
//	  Scenario: Who won the 2019 Brasileirao?          -> Test2019BrasileiraoChampion
//	Feature: Player Queries
//	  Scenario: Who is Neymar?                         -> TestNeymarLookup
//	  Scenario: Brazilian players at Brazilian clubs  -> TestBraziliansAtSantos
//	Feature: Statistical Analysis
//	  Scenario: Average goals and home win rate        -> TestBrasileirao2019LeagueStats
//	  Scenario: Biggest wins                           -> TestBiggestWinsAcrossDataset
//	Feature: Data Quality
//	  Scenario: Team name variations normalize         -> TestTeamNameVariationsNormalize
//	  Scenario: All six CSV files loadable             -> TestAllSixFilesLoadable
//	Feature: Query Performance
//	  Scenario: Simple lookups under 2s                -> TestSimpleLookupPerformance
package integration

import (
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"brazilian-soccer-mcp/internal/data"
	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/query"
)

const dataDir = "../data/kaggle"

var (
	store   *data.Store
	querier *query.Querier
	loadDur time.Duration
)

func TestMain(m *testing.M) {
	start := time.Now()
	s, err := data.LoadAll(dataDir)
	if err != nil {
		fmt.Fprintln(os.Stderr, "failed to load datasets:", err)
		os.Exit(1)
	}
	store = s
	querier = query.New(store.Matches, store.Players)
	loadDur = time.Since(start)
	os.Exit(m.Run())
}

func TestAllSixFilesLoadable(t *testing.T) {
	if len(store.Matches) < 20000 {
		t.Errorf("matches = %d, expected > 20000 across the five match files", len(store.Matches))
	}
	if len(store.Players) < 15000 {
		t.Errorf("players = %d, expected > 15000", len(store.Players))
	}
	// Every source file must have contributed.
	sources := map[string]int{}
	for _, m := range store.Matches {
		sources[m.Source]++
	}
	for _, f := range []string{
		"Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv",
		"Libertadores_Matches.csv", "BR-Football-Dataset.csv",
		"novo_campeonato_brasileiro.csv",
	} {
		if sources[f] == 0 {
			t.Errorf("no matches loaded from %s", f)
		}
	}
	t.Logf("loaded %d matches and %d players in %s", len(store.Matches), len(store.Players), loadDur)
	if loadDur > 15*time.Second {
		t.Errorf("load took %s, expected under 15s", loadDur)
	}
}

func TestListCompetitionsCoversAll(t *testing.T) {
	comps := querier.ListCompetitions()
	names := map[string]int{}
	for _, c := range comps {
		names[c.Competition] = c.Matches
	}
	for _, want := range []string{model.CompBrasileirao, model.CompCopaDoBrasil, model.CompLibertadores, model.CompHistorico, "Serie A"} {
		if names[want] == 0 {
			t.Errorf("competition %q missing from %v", want, names)
		}
	}
}

func TestFlamengoVsFluminense(t *testing.T) {
	got := querier.SearchMatches(query.MatchFilter{
		Team: "Flamengo", Opponent: "Fluminense", Competition: "Brasileirao",
	})
	if len(got) == 0 {
		t.Fatal("no Flamengo vs Fluminense matches found")
	}
	for _, m := range got {
		if m.Date.IsZero() {
			t.Errorf("match without date: %+v", m)
		}
		if m.Competition == "" || m.HomeTeam == "" || m.AwayTeam == "" {
			t.Errorf("incomplete match: %+v", m)
		}
	}
	t.Logf("Flamengo vs Fluminense in Brasileirao data: %d matches", len(got))
}

func TestSeasonAndCompetitionFilters(t *testing.T) {
	got := querier.SearchMatches(query.MatchFilter{Team: "Palmeiras", Season: 2019, Competition: "Brasileirao"})
	if len(got) == 0 {
		t.Fatal("no Palmeiras 2019 Brasileirao matches")
	}
	for _, m := range got {
		if m.Season != 2019 {
			t.Errorf("season filter leaked: %+v", m)
		}
	}
	cup := querier.SearchMatches(query.MatchFilter{Competition: "Copa do Brasil", Season: 2019})
	if len(cup) == 0 {
		t.Error("no Copa do Brasil 2019 matches")
	}
}

func TestHeadToHeadRecordConsistency(t *testing.T) {
	h := querier.HeadToHead("Flamengo", "Fluminense", query.MatchFilter{Competition: "Brasileirao"})
	if h.Total == 0 {
		t.Fatal("no h2h matches")
	}
	if h.TeamAWins+h.Draws+h.TeamBWins != h.Total || h.Total != len(h.Matches) {
		t.Errorf("record %d+%d+%d != total %d (len %d)", h.TeamAWins, h.Draws, h.TeamBWins, h.Total, len(h.Matches))
	}
}

func TestPalmeiras2019TeamStats(t *testing.T) {
	s := querier.TeamStats("Palmeiras", query.TeamStatsFilter{
		Season: 2019, Competition: "Brasileirao", Source: "Brasileirao_Matches.csv",
	})
	if s.Matches == 0 {
		t.Fatal("no Palmeiras 2019 matches")
	}
	if s.Wins+s.Draws+s.Losses != s.Matches {
		t.Errorf("record inconsistent: %d+%d+%d != %d", s.Wins, s.Draws, s.Losses, s.Matches)
	}
	if s.GoalsFor <= 0 || s.GoalsAgainst <= 0 {
		t.Errorf("goals missing: %+v", s)
	}
	t.Logf("Palmeiras 2019: %d matches, %dW %dD %dL, %d-%d", s.Matches, s.Wins, s.Draws, s.Losses, s.GoalsFor, s.GoalsAgainst)

	home := querier.TeamStats("Palmeiras", query.TeamStatsFilter{
		Season: 2019, Competition: "Brasileirao", Source: "Brasileirao_Matches.csv", Venue: "home",
	})
	if home.Matches == 0 || home.Matches > s.Matches {
		t.Errorf("home record inconsistent: %+v vs %+v", home, s)
	}
}

func Test2019BrasileiraoChampion(t *testing.T) {
	rows := querier.Standings("Brasileirao", 2019, "Brasileirao_Matches.csv")
	if len(rows) < 18 {
		t.Fatalf("standings has %d teams, expected ~20", len(rows))
	}
	top := rows[0]
	if !strings.Contains(strings.ToLower(top.Team), "flamengo") {
		t.Errorf("2019 champion = %q, expected Flamengo", top.Team)
	}
	if top.Points != 90 {
		t.Errorf("champion points = %d, expected 90", top.Points)
	}
	for i := 1; i < len(rows); i++ {
		if rows[i].Points > rows[i-1].Points {
			t.Errorf("standings not sorted at rank %d", rows[i].Rank)
		}
	}
	t.Logf("2019 champion: %s with %d points (%dW %dD %dL)", top.Team, top.Points, top.Wins, top.Draws, top.Losses)
}

func TestBrasileirao2019LeagueStats(t *testing.T) {
	s := querier.LeagueStats("Brasileirao", 2019, "Brasileirao_Matches.csv")
	if s.MatchesPlayed != 380 {
		t.Errorf("matches played = %d, expected 380", s.MatchesPlayed)
	}
	if s.AvgGoalsPerMatch < 2.0 || s.AvgGoalsPerMatch > 3.2 {
		t.Errorf("avg goals/match = %v, expected 2.0-3.2", s.AvgGoalsPerMatch)
	}
	if s.HomeWinRate < 35 || s.HomeWinRate > 60 {
		t.Errorf("home win rate = %v, expected 35-60%%", s.HomeWinRate)
	}
	if s.HomeWins+s.Draws+s.AwayWins != s.MatchesPlayed {
		t.Errorf("result counts inconsistent")
	}
}

func TestBiggestWinsAcrossDataset(t *testing.T) {
	got := querier.BiggestWins("", 0, "", 10)
	if len(got) != 10 {
		t.Fatalf("got %d matches, want 10", len(got))
	}
	for i := 1; i < len(got); i++ {
		if got[i].GoalDiff() > got[i-1].GoalDiff() {
			t.Errorf("not sorted by goal difference at %d", i)
		}
	}
	if got[0].GoalDiff() < 5 {
		t.Errorf("biggest win margin = %d, expected >= 5 somewhere in the data", got[0].GoalDiff())
	}
	t.Logf("biggest win: %s %d-%d %s (%s %d)", got[0].HomeTeam, got[0].HomeGoals, got[0].AwayGoals, got[0].AwayTeam, got[0].Competition, got[0].Season)
}

func TestNeymarLookup(t *testing.T) {
	got := querier.GetPlayer("Neymar")
	if len(got) == 0 {
		t.Fatal("Neymar not found in player data")
	}
	p := got[0]
	if !strings.EqualFold(p.Nationality, "Brazil") {
		t.Errorf("Neymar nationality = %q", p.Nationality)
	}
	if p.Overall < 88 {
		t.Errorf("Neymar overall = %d, expected >= 88 in this dataset", p.Overall)
	}
	t.Logf("Neymar: overall %d, club %s", p.Overall, p.Club)
}

func TestBraziliansAtSantos(t *testing.T) {
	// NOTE: this FIFA snapshot has no Flamengo rows; Santos is the
	// Brazilian club with the largest squad in the dataset (20 players).
	got := querier.SearchPlayers(query.PlayerFilter{Nationality: "Brazil", Club: "Santos", Limit: 50})
	if len(got) == 0 {
		t.Fatal("no Brazilian players at Santos")
	}
	for _, p := range got {
		if !strings.Contains(strings.ToLower(p.Club), "santos") {
			t.Errorf("club filter leaked: %q", p.Club)
		}
	}
	t.Logf("Brazilian players at Santos: %d", len(got))
}

func TestCrossFilePlayerAndMatchData(t *testing.T) {
	players := querier.SearchPlayers(query.PlayerFilter{Club: "Santos", Limit: 5})
	matches := querier.SearchMatches(query.MatchFilter{Team: "Santos", Limit: 5})
	if len(players) == 0 || len(matches) == 0 {
		t.Fatal("cross-file query returned nothing")
	}
}

func TestTeamNameVariationsNormalize(t *testing.T) {
	// "Palmeiras-SP" (Brasileirao file) and "Palmeiras" must resolve to the
	// same team across sources.
	withSuffix := querier.SearchMatches(query.MatchFilter{Team: "Palmeiras-SP", Season: 2019, Source: "Brasileirao_Matches.csv"})
	without := querier.SearchMatches(query.MatchFilter{Team: "Palmeiras", Season: 2019, Source: "Brasileirao_Matches.csv"})
	if len(withSuffix) == 0 || len(withSuffix) != len(without) {
		t.Errorf("name variation mismatch: %d vs %d", len(withSuffix), len(without))
	}
	// Historical file uses bare names; the same query must find them too.
	hist := querier.SearchMatches(query.MatchFilter{Team: "Santos", Season: 2003, Source: "novo_campeonato_brasileiro.csv"})
	if len(hist) == 0 {
		t.Error("no Santos 2003 matches in historical file")
	}
}

func TestSimpleLookupPerformance(t *testing.T) {
	start := time.Now()
	got := querier.SearchMatches(query.MatchFilter{Team: "Corinthians", Season: 2019, Competition: "Brasileirao"})
	elapsed := time.Since(start)
	if len(got) == 0 {
		t.Fatal("no Corinthians 2019 matches")
	}
	if elapsed > 2*time.Second {
		t.Errorf("simple lookup took %s, expected < 2s", elapsed)
	}
}

func TestAggregateQueryPerformance(t *testing.T) {
	start := time.Now()
	rows := querier.Standings("Brasileirao", 2018, "Brasileirao_Matches.csv")
	elapsed := time.Since(start)
	if len(rows) == 0 {
		t.Fatal("empty standings")
	}
	if elapsed > 5*time.Second {
		t.Errorf("aggregate query took %s, expected < 5s", elapsed)
	}
}
