package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// fixtureStore builds a small hand-made store for unit tests.
func fixtureStore() *Store {
	d := func(s string) time.Time { t, _ := time.Parse("2006-01-02", s); return t }
	mk := func(date, home, away string, hg, ag int, comp string, season int) Match {
		h, a := NormalizeTeam(home), NormalizeTeam(away)
		return Match{Date: d(date), Home: h.Name, Away: a.Name, HomeKey: h.Key, AwayKey: a.Key, HomeGoal: hg, AwayGoal: ag, HasScore: true, Competition: comp, Season: season}
	}
	return &Store{
		Matches: []Match{
			mk("2023-01-01", "Flamengo-RJ", "Fluminense-RJ", 2, 1, "Brasileirao", 2023),
			mk("2023-01-08", "Fluminense", "Flamengo", 0, 0, "Brasileirao", 2023),
			mk("2023-01-15", "Palmeiras-SP", "Flamengo", 3, 1, "Brasileirao", 2023),
			mk("2023-01-22", "Flamengo", "Palmeiras", 1, 1, "Copa do Brasil", 2023),
			mk("2022-12-31", "Flamengo", "Santos", 4, 0, "Brasileirao", 2022),
		},
		Players: []Player{
			{ID: 1, Name: "Neymar Jr", Nationality: "Brazil", Overall: 92, Club: "Paris Saint-Germain", Position: "LW"},
			{ID: 2, Name: "Gabriel Jesus", Nationality: "Brazil", Overall: 83, Club: "Manchester City", Position: "ST"},
			{ID: 3, Name: "Luimo Boas Santos", Nationality: "Brazil", Overall: 79, Club: "Santos", Position: "ST"},
			{ID: 4, Name: "Harry Kane", Nationality: "England", Overall: 90, Club: "Tottenham Hotspur", Position: "ST"},
		},
		Counts: map[string]int{},
	}
}

func TestSearchMatchesByTeamAndOpponent(t *testing.T) {
	s := fixtureStore()
	if got := s.SearchMatches(MatchQuery{Team: "Flamengo", Opponent: "Fluminense"}); len(got) != 2 {
		t.Fatalf("want 2 Flamengo-Fluminense, got %d: %+v", len(got), got)
	}
	if got := s.SearchMatches(MatchQuery{Team: "Flamengo", Season: 2022}); len(got) != 1 {
		t.Fatalf("want 1 Flamengo 2022, got %d", len(got))
	}
	if got := s.SearchMatches(MatchQuery{Team: "Palmeiras"}); len(got) != 2 {
		t.Fatalf("want 2 Palmeiras (suffix-insensitive), got %d", len(got))
	}
}

func TestHeadToHeadAndTeamStats(t *testing.T) {
	s := fixtureStore()
	h := s.HeadToHead("Flamengo", "Fluminense", "", 0)
	if h.WinsA != 1 || h.WinsB != 0 || h.Draws != 1 || h.Matches != 2 || h.GoalsA != 2 || h.GoalsB != 1 {
		t.Fatalf("unexpected H2H: %+v", h)
	}
	r := s.TeamStats("Flamengo", "Brasileirao", 2023, false, false)
	if r.Wins != 1 || r.Draws != 1 || r.Losses != 1 || r.GoalsFor != 3 || r.GoalsAgainst != 4 {
		t.Fatalf("unexpected stats: %+v", r)
	}
	home := s.TeamStats("Flamengo", "Brasileirao", 2023, true, false)
	if home.Matches != 1 || home.HomeWins != 1 {
		t.Fatalf("unexpected home stats: %+v", home)
	}
}

func TestStandingsFixture(t *testing.T) {
	s := fixtureStore()
	rows := s.Standings("Brasileirao", 2023)
	if len(rows) != 3 || rows[0].Team != "Flamengo" || rows[0].Points != 4 {
		t.Fatalf("unexpected standings: %+v", rows)
	}
	if rows[1].Team != "Palmeiras" || rows[1].Points != 3 { // 3 pts in 1 match, goal diff breaks tie with Fluminense below
		t.Fatalf("unexpected second place: %+v", rows)
	}
}

func TestPlayersFixture(t *testing.T) {
	s := fixtureStore()
	if got := s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 10}); len(got) != 3 || got[0].Name != "Neymar Jr" {
		t.Fatalf("brazilian players: %+v", got)
	}
	if got := s.SearchPlayers(PlayerQuery{Club: "Santos"}); len(got) != 1 || got[0].Name != "Luimo Boas Santos" {
		t.Fatalf("Santos players: %+v", got)
	}
	if got := s.SearchPlayers(PlayerQuery{Position: "forward"}); len(got) != 4 { // 1 LW + 3 ST
		t.Fatalf("forwards: %+v", got)
	}
	if got := s.SearchPlayers(PlayerQuery{Name: "gabriel"}); len(got) != 1 || got[0].Name != "Gabriel Jesus" {
		t.Fatalf("gabriel search: %+v", got)
	}
}

func TestDedupMatches(t *testing.T) {
	s := fixtureStore()
	dup := s.Matches[0]
	dup.Date = dup.Date.Add(24 * time.Hour) // next day, same fixture/score
	s.Matches = append(s.Matches, dup)
	s.dedupMatches()
	if len(s.Matches) != 5 {
		t.Fatalf("want 5 after dedup, got %d", len(s.Matches))
	}
}

func TestCompetitionStatsAndBiggestWins(t *testing.T) {
	s := fixtureStore()
	st := s.CompetitionStats("Brasileirao", 2023)
	if st.Matches != 3 || st.HomeWins != 2 || st.Draws != 1 {
		t.Fatalf("stats: %+v", st)
	}
	bw := s.BiggestWins("Brasileirao", 0, 2)
	if bw[0].HomeGoal-bw[0].AwayGoal != 4 { // Flamengo 4-0 Santos
		t.Fatalf("biggest win: %+v", bw)
	}
}

func TestLoadFixtureDir(t *testing.T) {
	dir := t.TempDir()
	write := func(name, content string) {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	write("Brasileirao_Matches.csv", "\"datetime\",\"home_team\",\"home_team_state\",\"away_team\",\"away_team_state\",\"home_goal\",\"away_goal\",\"season\",\"round\"\n2012-05-19 18:30:00,\"Palmeiras-SP\",\"SP\",\"Flamengo-RJ\",\"RJ\",1,1,2012,1\n2012-05-20 18:30:00,\"Flamengo-RJ\",\"RJ\",\"Palmeiras-SP\",\"SP\",NA,NA,2012,2\n")
	write("BR-Football-Dataset.csv", "tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners\nSerie A,Palmeiras,1.0,1.0,Flamengo,2.0,4.0,75.0,104.0,8.0,13.0,20:00:00,2012-05-19,0.0,0.0,DRAW,DRAW,6.0\n")
	s, err := LoadStore(dir)
	if err != nil {
		t.Fatal(err)
	}
	// NA row dropped, BR row deduped against Brasileirao row.
	if len(s.Matches) != 1 || s.Matches[0].Competition != "Brasileirao" {
		t.Fatalf("fixture load: %+v", s.Matches)
	}
	if s.Counts["fifa_data.csv"] != 0 {
		t.Fatalf("missing players file should be tolerated")
	}
}

// --- Real-data integration tests (data/kaggle is part of the repo) ---

func loadReal(t *testing.T) *Store {
	t.Helper()
	s, err := LoadStore("data/kaggle")
	if err != nil {
		t.Skipf("real data not available: %v", err)
	}
	return s
}

func TestRealDataCounts(t *testing.T) {
	s := loadReal(t)
	if len(s.Players) < 18000 {
		t.Fatalf("players: %d", len(s.Players))
	}
	if len(s.Matches) < 15000 || len(s.Matches) > 19000 {
		t.Fatalf("deduped matches: %d", len(s.Matches))
	}
	for _, f := range []string{"Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv", "BR-Football-Dataset.csv", "novo_campeonato_brasileiro.csv", "fifa_data.csv"} {
		if s.Counts[f] == 0 {
			t.Errorf("no rows parsed from %s", f)
		}
	}
}

func TestRealStandingsKnownChampions(t *testing.T) {
	s := loadReal(t)
	// Independently known champions: Flamengo 2019 (90 pts), Fluminense 2012 (77), Palmeiras 2022 (85).
	for _, tc := range []struct {
		season, points int
		champion       string
	}{{2019, 90, "Flamengo"}, {2012, 77, "Fluminense"}, {2022, 85, "Palmeiras"}, {2005, 81, "Corinthians"}} {
		rows := s.Standings("Brasileirao", tc.season)
		if len(rows) == 0 || rows[0].Team != tc.champion || rows[0].Points != tc.points {
			t.Errorf("%d champion = %+v, want %s %d pts", tc.season, rows[:min(1, len(rows))], tc.champion, tc.points)
		}
	}
}

func TestRealPlayerSearch(t *testing.T) {
	s := loadReal(t)
	ps := s.SearchPlayers(PlayerQuery{Name: "Neymar"})
	if len(ps) == 0 || ps[0].Overall != 92 {
		t.Fatalf("Neymar: %+v", ps)
	}
	br := s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 5})
	if len(br) != 5 || br[0].Name != "Neymar Jr" {
		t.Fatalf("top Brazilians: %+v", br)
	}
	if got := s.SearchPlayers(PlayerQuery{Club: "Santos"}); len(got) == 0 {
		t.Fatal("expected players at Santos")
	}
	if got := s.SearchPlayers(PlayerQuery{Club: "Flamengo"}); len(got) != 0 {
		t.Fatalf("dataset has no Flamengo club players, got %d", len(got))
	}
}

func TestRealHeadToHeadFlamengoFluminense(t *testing.T) {
	s := loadReal(t)
	h := s.HeadToHead("Flamengo", "Fluminense", "", 0)
	if h.Matches < 40 || h.WinsA+h.WinsB+h.Draws != h.Matches {
		t.Fatalf("H2H: %+v", h)
	}
}

func min(a, b int) int {
	if a < b {
		return a
	}
	return b
}

func TestAskRealQuestions(t *testing.T) {
	s := loadReal(t)
	qs := []struct{ q, wantSubstr string }{
		{"Who won the 2019 Brasileirao?", "Flamengo"},
		{"What is Corinthians' home record in 2022?", "Corinthians home record"},
		{"Show me all Flamengo vs Fluminense matches", "wins"},
		{"When did Flamengo last play Corinthians?", "Most recent"},
		{"What is the average goals per match in the Brasileirao?", "goals per match"},
		{"Who are the top Brazilian players?", "Neymar"},
		{"What competitions has Palmeiras played in?", "Palmeiras has played in"},
		{"Show me the biggest wins in the dataset", "Biggest wins"},
		{"Which team has the best home record?", ""},
		{"Find all matches Palmeiras played in 2023", "Palmeiras"},
		{"Show me all derbies in 2023", "Derby"},
	}
	for _, tc := range qs {
		ans := s.Ask(tc.q)
		if tc.wantSubstr != "" && !strings.Contains(ans, tc.wantSubstr) {
			t.Errorf("Ask(%q) = %q, want substring %q", tc.q, ans, tc.wantSubstr)
		}
		if ans == "" {
			t.Errorf("Ask(%q) returned empty", tc.q)
		}
	}
}
