package query

import (
	"testing"
	"time"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/normalize"
)

const (
	bras = "Brasileirao_Matches.csv"
	cup  = "Brazilian_Cup_Matches.csv"
	lib  = "Libertadores_Matches.csv"
)

// fixture builds a small deterministic dataset used across the query tests.
func fixture() *Querier {
	mk := func(dateStr, comp string, season int, home, away string, hg, ag int, round, stage, source string) model.Match {
		t, err := time.Parse("2006-01-02", dateStr)
		if err != nil {
			panic(err)
		}
		return model.Match{
			Competition: comp, Season: season, Date: t,
			HomeTeam: home, AwayTeam: away, HomeGoals: hg, AwayGoals: ag,
			Round: round, Stage: stage, Source: source,
			HomeKey: normalize.NormalizeTeamKey(home),
			AwayKey: normalize.NormalizeTeamKey(away),
		}
	}
	matches := []model.Match{
		mk("2023-01-10", model.CompBrasileirao, 2023, "Palmeiras-SP", "Flamengo-RJ", 2, 0, "1", "", bras),
		mk("2023-02-10", model.CompBrasileirao, 2023, "Flamengo-RJ", "Sao Paulo", 2, 1, "2", "", bras),
		mk("2023-03-10", model.CompBrasileirao, 2023, "Sao Paulo", "Palmeiras-SP", 1, 1, "3", "", bras),
		mk("2023-04-10", model.CompBrasileirao, 2023, "Flamengo-RJ", "Sao Paulo", 1, 1, "4", "", bras),
		mk("2023-06-10", model.CompBrasileirao, 2023, "Flamengo-RJ", "Palmeiras-SP", 0, 0, "5", "", bras),
		mk("2019-06-01", model.CompBrasileirao, 2019, "Flamengo-RJ", "Fluminense", 3, 0, "11", "", bras),
		mk("2023-05-10", model.CompCopaDoBrasil, 2023, "Sao Paulo", "Flamengo-RJ", 1, 3, "4", "", cup),
		mk("2018-08-08", model.CompLibertadores, 2018, "Santos-SP", "Flamengo-RJ", 4, 0, "", "group stage", lib),
	}
	players := []model.Player{
		{ID: "1", Name: "Neymar Jr", Age: 27, Nationality: "Brazil", Overall: 91, Potential: 93, Club: "Paris Saint-Germain", Position: "LW"},
		{ID: "2", Name: "Gabriel Barbosa", Age: 27, Nationality: "Brazil", Overall: 85, Potential: 90, Club: "Flamengo", Position: "ST"},
		{ID: "3", Name: "Alisson", Age: 26, Nationality: "Brazil", Overall: 89, Potential: 90, Club: "Liverpool", Position: "GK"},
		{ID: "4", Name: "L. Messi", Age: 31, Nationality: "Argentina", Overall: 94, Potential: 94, Club: "FC Barcelona", Position: "RF"},
		{ID: "5", Name: "Casemiro", Age: 27, Nationality: "Brazil", Overall: 89, Potential: 90, Club: "Real Madrid", Position: "CDM"},
	}
	return New(matches, players)
}

func TestSearchMatchesByTeam(t *testing.T) {
	q := fixture()
	got := q.SearchMatches(MatchFilter{Team: "Palmeiras"})
	if len(got) != 3 {
		t.Fatalf("Palmeiras matches = %d, want 3", len(got))
	}
	// Sorted by date ascending.
	if !got[0].Date.Before(got[1].Date) || !got[1].Date.Before(got[2].Date) {
		t.Errorf("results not sorted by date: %v", got)
	}
}

func TestSearchMatchesTeamAndOpponent(t *testing.T) {
	q := fixture()
	got := q.SearchMatches(MatchFilter{Team: "Flamengo", Opponent: "Fluminense"})
	if len(got) != 1 {
		t.Fatalf("got %d matches, want 1", len(got))
	}
	m := got[0]
	if m.HomeTeam != "Flamengo-RJ" || m.AwayTeam != "Fluminense" || m.HomeGoals != 3 || m.AwayGoals != 0 {
		t.Errorf("unexpected match: %+v", m)
	}
	if m.Date.Year() != 2019 {
		t.Errorf("wrong match year: %v", m.Date)
	}
}

func TestSearchMatchesCompetitionAndSeason(t *testing.T) {
	q := fixture()
	got := q.SearchMatches(MatchFilter{Competition: "copa do brasil"})
	if len(got) != 1 || got[0].Competition != model.CompCopaDoBrasil {
		t.Errorf("cup filter = %+v", got)
	}
	got = q.SearchMatches(MatchFilter{Competition: "libertadores"})
	if len(got) != 1 || got[0].Stage != "group stage" {
		t.Errorf("libertadores filter = %+v", got)
	}
	got = q.SearchMatches(MatchFilter{Season: 2019})
	if len(got) != 1 {
		t.Errorf("season filter = %d matches, want 1", len(got))
	}
	got = q.SearchMatches(MatchFilter{Source: cup})
	if len(got) != 1 {
		t.Errorf("source filter = %d matches, want 1", len(got))
	}
}

func TestSearchMatchesDateRange(t *testing.T) {
	q := fixture()
	from := time.Date(2023, 4, 1, 0, 0, 0, 0, time.UTC)
	to := time.Date(2023, 12, 31, 0, 0, 0, 0, time.UTC)
	got := q.SearchMatches(MatchFilter{DateFrom: &from, DateTo: &to})
	if len(got) != 3 {
		t.Fatalf("date range = %d matches, want 3 (Apr, May, Jun 2023)", len(got))
	}
	for _, m := range got {
		if m.Date.Before(from) || m.Date.After(to) {
			t.Errorf("match outside range: %v", m.Date)
		}
	}
}

func TestSearchMatchesLimit(t *testing.T) {
	q := fixture()
	got := q.SearchMatches(MatchFilter{Limit: 2})
	if len(got) != 2 {
		t.Fatalf("limit = %d, want 2", len(got))
	}
	if !got[0].Date.Equal(time.Date(2018, 8, 8, 0, 0, 0, 0, time.UTC)) {
		t.Errorf("earliest match should come first, got %v", got[0].Date)
	}
}

func TestHeadToHead(t *testing.T) {
	q := fixture()
	h := q.HeadToHead("Flamengo", "Palmeiras", MatchFilter{})
	if h.Total != 2 || len(h.Matches) != 2 {
		t.Fatalf("h2h total = %d, want 2", h.Total)
	}
	// From Flamengo's perspective: 2023-01-10 loss 0-2, 2023-06-10 draw 0-0.
	if h.TeamAWins != 0 || h.Draws != 1 || h.TeamBWins != 1 {
		t.Errorf("record = %dW %dD %dL", h.TeamAWins, h.Draws, h.TeamBWins)
	}
	if h.TeamAGoals != 0 || h.TeamBGoals != 2 {
		t.Errorf("goals = %d-%d", h.TeamAGoals, h.TeamBGoals)
	}
	// Competition filter applies.
	h2 := q.HeadToHead("Flamengo", "Palmeiras", MatchFilter{Competition: "Copa do Brasil"})
	if h2.Total != 0 {
		t.Errorf("filtered h2h = %d, want 0", h2.Total)
	}
}

func TestTeamStats(t *testing.T) {
	q := fixture()
	s := q.TeamStats("Palmeiras", TeamStatsFilter{Season: 2023})
	if s.Matches != 3 || s.Wins != 1 || s.Draws != 2 || s.Losses != 0 {
		t.Errorf("record = %+v", s)
	}
	if s.GoalsFor != 3 || s.GoalsAgainst != 1 {
		t.Errorf("goals = %d-%d", s.GoalsFor, s.GoalsAgainst)
	}
	if s.WinRate != 33.3 {
		t.Errorf("win rate = %v", s.WinRate)
	}
	home := q.TeamStats("Palmeiras", TeamStatsFilter{Season: 2023, Venue: "home"})
	if home.Matches != 1 || home.Wins != 1 || home.GoalsFor != 2 || home.GoalsAgainst != 0 {
		t.Errorf("home record = %+v", home)
	}
	away := q.TeamStats("Flamengo", TeamStatsFilter{Season: 2023, Competition: model.CompBrasileirao, Venue: "away"})
	// Flamengo's only 2023 Brasileirao away match is the 0-2 loss at Palmeiras.
	if away.Matches != 1 || away.Losses != 1 || away.Draws != 0 || away.GoalsFor != 0 {
		t.Errorf("flamengo away = %+v", away)
	}
}

func TestStandings(t *testing.T) {
	q := fixture()
	rows := q.Standings("Brasileirao", 2023, "")
	if len(rows) != 3 {
		t.Fatalf("standings rows = %d, want 3", len(rows))
	}
	if rows[0].Team != "Palmeiras-SP" || rows[0].Points != 5 || rows[0].Rank != 1 {
		t.Errorf("first = %+v", rows[0])
	}
	if rows[1].Team != "Flamengo-RJ" || rows[1].Points != 5 {
		t.Errorf("second = %+v", rows[1])
	}
	if rows[2].Team != "Sao Paulo" || rows[2].Points != 2 {
		t.Errorf("third = %+v", rows[2])
	}
	// Goal difference tiebreak: Palmeiras and Flamengo both have 5 points;
	// Palmeiras (+2) must outrank Flamengo (-1).
	if rows[0].GoalDiff <= rows[1].GoalDiff {
		t.Errorf("expected Palmeiras ahead on goal difference, got %d vs %d", rows[0].GoalDiff, rows[1].GoalDiff)
	}
	if rows[0].Played != 3 || rows[1].Played != 4 || rows[2].Played != 3 {
		t.Errorf("played = %d/%d/%d", rows[0].Played, rows[1].Played, rows[2].Played)
	}
}

func TestLeagueStats(t *testing.T) {
	q := fixture()
	s := q.LeagueStats("", 0, "")
	if s.MatchesPlayed != 8 {
		t.Fatalf("matches = %d, want 8", s.MatchesPlayed)
	}
	if s.TotalGoals != 20 {
		t.Errorf("total goals = %d, want 20", s.TotalGoals)
	}
	if s.AvgGoalsPerMatch != 2.5 {
		t.Errorf("avg = %v, want 2.5", s.AvgGoalsPerMatch)
	}
	if s.HomeWins != 4 || s.Draws != 3 || s.AwayWins != 1 {
		t.Errorf("results = %d/%d/%d", s.HomeWins, s.Draws, s.AwayWins)
	}
	if s.HomeWinRate != 50.0 {
		t.Errorf("home win rate = %v", s.HomeWinRate)
	}
}

func TestBiggestWins(t *testing.T) {
	q := fixture()
	got := q.BiggestWins("", 0, "", 3)
	if len(got) != 3 {
		t.Fatalf("got %d, want 3", len(got))
	}
	if got[0].HomeTeam != "Santos-SP" || got[0].GoalDiff() != 4 {
		t.Errorf("first = %+v", got[0])
	}
	if got[1].GoalDiff() != 3 {
		t.Errorf("second diff = %d, want 3", got[1].GoalDiff())
	}
}

func TestListTeamsAndCompetitions(t *testing.T) {
	q := fixture()
	teams := q.ListTeams("", 0, "")
	if len(teams) != 5 {
		t.Errorf("teams = %d, want 5 (Palmeiras, Flamengo, Sao Paulo, Fluminense, Santos)", len(teams))
	}
	comps := q.ListCompetitions()
	if len(comps) != 3 {
		t.Errorf("competitions = %d, want 3", len(comps))
	}
	for _, c := range comps {
		if c.Competition == model.CompBrasileirao && (c.MinSeason != 2019 || c.MaxSeason != 2023) {
			t.Errorf("brasileirao seasons = %d-%d", c.MinSeason, c.MaxSeason)
		}
	}
}

func TestSearchPlayers(t *testing.T) {
	q := fixture()

	brazilians := q.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 50})
	if len(brazilians) != 4 {
		t.Errorf("brazilians = %d, want 4", len(brazilians))
	}
	// Default sort: overall descending.
	if brazilians[0].Name != "Neymar Jr" || brazilians[0].Overall != 91 {
		t.Errorf("top brazilian = %+v", brazilians[0])
	}

	fla := q.SearchPlayers(PlayerFilter{Club: "Flamengo"})
	if len(fla) != 1 || fla[0].Name != "Gabriel Barbosa" {
		t.Errorf("flamengo players = %+v", fla)
	}

	forwards := q.SearchPlayers(PlayerFilter{Position: "forward", Limit: 50})
	if len(forwards) != 3 {
		t.Errorf("forwards = %d, want 3 (Neymar LW, Gabigol ST, Messi RF)", len(forwards))
	}
	gks := q.SearchPlayers(PlayerFilter{Position: "goalkeeper"})
	if len(gks) != 1 || gks[0].Name != "Alisson" {
		t.Errorf("goalkeepers = %+v", gks)
	}

	top := q.SearchPlayers(PlayerFilter{MinOverall: 90})
	if len(top) != 2 || top[0].Name != "L. Messi" {
		t.Errorf("min overall 90 = %+v", top)
	}

	byName := q.SearchPlayers(PlayerFilter{SortBy: "name", Limit: 50})
	if byName[0].Name != "Alisson" || byName[4].Name != "Neymar Jr" {
		t.Errorf("name sort = %+v", byName)
	}

	none := q.SearchPlayers(PlayerFilter{Name: "Zidane"})
	if len(none) != 0 {
		t.Errorf("expected no players, got %+v", none)
	}
}

func TestGetPlayer(t *testing.T) {
	q := fixture()
	got := q.GetPlayer("neymar")
	if len(got) != 1 || got[0].Name != "Neymar Jr" {
		t.Errorf("get_player = %+v", got)
	}
	if len(q.GetPlayer("nobody")) != 0 {
		t.Errorf("expected empty result")
	}
}
