package query

import (
	"brazilian-soccer-mcp/internal/dataset"
	"errors"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"
)

var (
	loadOnce   sync.Once
	testEngine *Engine
	loadErr    error
)

// engine returns the shared test engine (dataset loaded once per test run).
func engine(t *testing.T) *Engine {
	t.Helper()
	loadOnce.Do(func() {
		_, thisFile, _, ok := runtime.Caller(0)
		if !ok {
			loadErr = errors.New("cannot resolve caller path")
			return
		}
		root := filepath.Join(filepath.Dir(thisFile), "..", "..")
		ds, err := dataset.LoadAll(filepath.Join(root, "data", "kaggle"))
		if err != nil {
			loadErr = err
			return
		}
		testEngine = NewEngine(ds)
	})
	if loadErr != nil {
		t.Fatalf("dataset load failed: %v", loadErr)
	}
	return testEngine
}

func TestResolveTeamVariants(t *testing.T) {
	e := engine(t)
	cases := []struct {
		query string
		want  string
	}{
		{"Flamengo", "flamengo"},
		{"Flamengo-RJ", "flamengo"},
		{"flamengo - rj", "flamengo"},
		{"PALMEIRAS", "palmeiras"},
		{"Palmeiras-SP", "palmeiras"},
		{"São Paulo", "sao-paulo"},
		{"Sao Paulo FC", "sao-paulo"},
		{"Grêmio", "gremio"},
		{"Gremio", "gremio"},
		{"Vasco", "vasco"},
		{"Vasco da Gama", "vasco"},
		{"Atlético-MG", "atletico-mg"},
		{"America MG", "america-mg"},
		{"Atlético Mineiro", "atletico-mg"},
		{"Athletico-PR", "athletico-pr"},
		{"Athletico Paranaense", "athletico-pr"},
		{"Botafogo-PB", "botafogo-pb"},
		{"Botafogo-SP", "botafogo-sp"},
		{"Santos-AP", "santos-ap"},
		{"Flamengo-PI", "flamengo-pi"},
	}
	for _, c := range cases {
		key, _, err := e.ResolveTeam(c.query)
		if err != nil {
			t.Errorf("ResolveTeam(%q) error: %v", c.query, err)
			continue
		}
		if key != c.want {
			t.Errorf("ResolveTeam(%q) = %q, want %q", c.query, key, c.want)
		}
	}

	// Ambiguous/unknown queries must fail with candidates, not guess.
	if _, _, err := e.ResolveTeam("Team不存在XYZ"); err == nil {
		t.Error("expected error for unknown team")
	}
}

func TestResolveCompetition(t *testing.T) {
	e := engine(t)
	cases := []struct {
		query string
		want  string
	}{
		{"brasileirao", "brasileirao"},
		{"Brasileirão", "brasileirao"},
		{"Brasileirao Serie A", "brasileirao"},
		{"Copa do Brasil", "copa-do-brasil"},
		{"copa do brasil", "copa-do-brasil"},
		{"Libertadores", "libertadores"},
		{"Copa Libertadores", "libertadores"},
		{"Serie A", "serie-a"},
		{"Série B", "serie-b"},
		{"serie c", "serie-c"},
	}
	for _, c := range cases {
		got, err := e.ResolveCompetition(c.query)
		if err != nil {
			t.Errorf("ResolveCompetition(%q) error: %v", c.query, err)
			continue
		}
		if got != c.want {
			t.Errorf("ResolveCompetition(%q) = %q, want %q", c.query, got, c.want)
		}
	}
	if _, err := e.ResolveCompetition("Nonsense Cup"); err == nil {
		t.Error("expected error for unknown competition")
	}
}

func TestSearchMatchesByTeamAndSeason(t *testing.T) {
	e := engine(t)
	res, err := e.SearchMatches(MatchFilter{Team: "Palmeiras", Season: 2022, Limit: 200})
	if err != nil {
		t.Fatalf("SearchMatches: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("expected Palmeiras 2022 matches")
	}
	for _, m := range res.Matches {
		if m.Season != 2022 {
			t.Errorf("match %v has season %d, want 2022", m.Date, m.Season)
		}
	}
	// Name variants must find the same set.
	res2, err := e.SearchMatches(MatchFilter{Team: "Palmeiras-SP", Season: 2022, Limit: 200})
	if err != nil {
		t.Fatalf("SearchMatches variant: %v", err)
	}
	if res2.Total != res.Total {
		t.Errorf("Palmeiras-SP found %d, Palmeiras found %d", res2.Total, res.Total)
	}
}

func TestSearchMatchesDateRange(t *testing.T) {
	e := engine(t)
	res, err := e.SearchMatches(MatchFilter{
		Competition: "brasileirao", Season: 2019,
		DateFrom: "2019-07-01", DateTo: "2019-07-31", Limit: 500,
	})
	if err != nil {
		t.Fatalf("SearchMatches: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("expected July 2019 Brasileirão matches")
	}
	for _, m := range res.Matches {
		if !strings.HasPrefix(m.Date, "2019-07") {
			t.Errorf("match outside July 2019: %v", m.Date)
		}
	}
	// Brazilian date format accepted too.
	res2, err := e.SearchMatches(MatchFilter{
		Competition: "brasileirao", Season: 2019,
		DateFrom: "01/07/2019", DateTo: "31/07/2019", Limit: 500,
	})
	if err != nil {
		t.Fatalf("SearchMatches BR dates: %v", err)
	}
	if res2.Total != res.Total {
		t.Errorf("BR date format found %d, ISO found %d", res2.Total, res.Total)
	}
}

func TestSearchMatchesCupFinal(t *testing.T) {
	e := engine(t)
	// Copa do Brasil finals are round 8.
	res, err := e.SearchMatches(MatchFilter{Competition: "copa-do-brasil", Round: "8", Season: 2019, Limit: 10})
	if err != nil {
		t.Fatalf("SearchMatches: %v", err)
	}
	if res.Total < 2 {
		t.Fatalf("expected two-legged 2019 Copa do Brasil final, got %d matches", res.Total)
	}
	for _, m := range res.Matches {
		if m.Round != "8" {
			t.Errorf("expected round 8, got %q", m.Round)
		}
	}
	// Libertadores finals via stage (2013 has both legs recorded).
	res2, err := e.SearchMatches(MatchFilter{Competition: "libertadores", Stage: "final", Season: 2013, Limit: 10})
	if err != nil {
		t.Fatalf("SearchMatches lib: %v", err)
	}
	if res2.Total < 2 {
		t.Fatalf("expected two-legged 2013 Libertadores final, got %d", res2.Total)
	}
	// Some seasons record only one leg; the filter must still work.
	res3, err := e.SearchMatches(MatchFilter{Competition: "libertadores", Stage: "final", Season: 2019, Limit: 10})
	if err != nil {
		t.Fatalf("SearchMatches lib 2019: %v", err)
	}
	if res3.Total < 1 {
		t.Errorf("expected at least one 2019 Libertadores final match, got %d", res3.Total)
	}
}

func TestSearchMatchesDerbyOnly(t *testing.T) {
	e := engine(t)
	res, err := e.SearchMatches(MatchFilter{DerbyOnly: true, Limit: 1000})
	if err != nil {
		t.Fatalf("SearchMatches: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("expected derby matches in dataset")
	}
	// Every returned match must be between a known derby pair (display names).
	derbyDisplay := map[[2]string]bool{
		{"Flamengo", "Fluminense"}:  true,
		{"Fluminense", "Flamengo"}:  true,
		{"Grêmio", "Internacional"}: true,
		{"Internacional", "Grêmio"}: true,
		{"Atlético-MG", "Cruzeiro"}: true,
		{"Cruzeiro", "Atlético-MG"}: true,
	}
	for _, m := range res.Matches {
		if !derbyDisplay[[2]string{m.HomeTeam, m.AwayTeam}] {
			t.Errorf("non-derby match returned: %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}
	text := res.Text()
	if !strings.Contains(text, "derbies only") {
		t.Errorf("description should mention derby filter: %s", text[:80])
	}
}

func TestHeadToHead(t *testing.T) {
	e := engine(t)
	res, err := e.HeadToHead("Flamengo", "Fluminense", "", 0)
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	if len(res.Matches) == 0 {
		t.Fatal("expected Flamengo-Fluminense matches")
	}
	if res.WinsA+res.Draws+res.WinsB != len(res.Matches) {
		t.Errorf("tally inconsistent: %d+%d+%d != %d", res.WinsA, res.Draws, res.WinsB, len(res.Matches))
	}
	// Chronological order, and the most recent match is the last one.
	for i := 1; i < len(res.Matches); i++ {
		if res.Matches[i].Date < res.Matches[i-1].Date {
			t.Fatal("matches not chronological")
		}
	}
	// Both teams must appear in every match (in some orientation).
	for _, m := range res.Matches {
		if m.HomeTeam != "Flamengo" && m.HomeTeam != "Fluminense" {
			t.Errorf("unexpected home team %q", m.HomeTeam)
		}
	}
	// Same-team query must explain itself rather than return an empty list.
	same, err := e.HeadToHead("Flamengo", "Flamengo-RJ", "", 0)
	if err != nil {
		t.Fatalf("HeadToHead same: %v", err)
	}
	if !strings.Contains(same.Note, "same club") {
		t.Errorf("expected same-club note, got %q", same.Note)
	}
	// Unknown team must error with candidates.
	if _, err := e.HeadToHead("Flamengo", "XYZ Nonexistent", "", 0); err == nil {
		t.Error("expected error for unknown team")
	}
}

func TestTeamStats(t *testing.T) {
	e := engine(t)
	res, err := e.TeamStats("Corinthians", "brasileirao", 2022, "home")
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	if res.Record.Matches == 0 {
		t.Fatal("expected Corinthians 2022 home matches")
	}
	if res.Record.Wins+res.Record.Draws+res.Record.Losses != res.Record.Matches {
		t.Error("W+D+L != matches")
	}
	rate := 100 * float64(res.Record.Wins) / float64(res.Record.Matches)
	if diff := rate - res.Record.WinRate(); diff > 0.01 || diff < -0.01 {
		t.Errorf("win rate inconsistent: %f vs %f", rate, res.Record.WinRate())
	}
	// All-scope stats must include the home/away split and a breakdown.
	all, err := e.TeamStats("Palmeiras", "", 0, "all")
	if err != nil {
		t.Fatalf("TeamStats all: %v", err)
	}
	if all.HomeRecord.Matches+all.AwayRecord.Matches != all.Record.Matches {
		t.Errorf("home+away (%d+%d) != all (%d)", all.HomeRecord.Matches, all.AwayRecord.Matches, all.Record.Matches)
	}
	if len(all.Breakdown) < 3 {
		t.Errorf("expected Palmeiras to appear in >=3 competitions, got %d", len(all.Breakdown))
	}
	if !strings.Contains(all.RecentForm, "-") && all.Record.Matches > 1 {
		t.Errorf("expected recent form string, got %q", all.RecentForm)
	}
}

func TestStandings2019Brasileirao(t *testing.T) {
	e := engine(t)
	res, err := e.Standings("brasileirao", 2019, "")
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if res.Format != "league" {
		t.Fatalf("format = %q, want league", res.Format)
	}
	if len(res.Rows) < 18 {
		t.Fatalf("expected ~20 teams in 2019 table, got %d", len(res.Rows))
	}
	// Sorted by points desc.
	for i := 1; i < len(res.Rows); i++ {
		if res.Rows[i].Points > res.Rows[i-1].Points {
			t.Fatal("table not sorted by points")
		}
	}
	// Internal consistency: points = 3W+D, GF/GA balance across the table.
	var sumGF, sumGA, sumP int
	for _, r := range res.Rows {
		if r.Points != 3*r.Wins+r.Draws {
			t.Errorf("%s: points %d != 3*%d+%d", r.Team, r.Points, r.Wins, r.Draws)
		}
		if r.Played != r.Wins+r.Draws+r.Losses {
			t.Errorf("%s: played inconsistent", r.Team)
		}
		sumGF += r.GoalsFor
		sumGA += r.GoalsAgainst
		sumP += r.Played
	}
	if sumGF != sumGA {
		t.Errorf("goals for %d != goals against %d across table", sumGF, sumGA)
	}
	if sumP != 2*res.Matches {
		t.Errorf("sum of played %d != 2*matches %d", sumP, 2*res.Matches)
	}
	// The specification's example: Flamengo top with 90 points.
	if res.Rows[0].Team != "Flamengo" || res.Rows[0].Points != 90 {
		t.Errorf("champion = %s (%d pts), want Flamengo (90 pts)", res.Rows[0].Team, res.Rows[0].Points)
	}
	if !strings.Contains(res.Champion, "Flamengo") {
		t.Errorf("champion string missing Flamengo: %q", res.Champion)
	}
}

func TestStandingsKnockout(t *testing.T) {
	e := engine(t)
	res, err := e.Standings("copa-do-brasil", 2019, "")
	if err != nil {
		t.Fatalf("Standings cup: %v", err)
	}
	if res.Format != "knockout" {
		t.Fatalf("format = %q, want knockout", res.Format)
	}
	if len(res.Knockout) == 0 {
		t.Fatal("expected knockout round summary")
	}
	var finalInfo *KnockoutInfo
	for i, k := range res.Knockout {
		if k.Label == "Final" {
			finalInfo = &res.Knockout[i]
		}
	}
	if finalInfo == nil || finalInfo.Matches < 2 {
		t.Fatalf("expected a two-legged Final section, got %+v", finalInfo)
	}
	// Libertadores 2018 bracket-ish summary.
	lib, err := e.Standings("libertadores", 2018, "")
	if err != nil {
		t.Fatalf("Standings lib: %v", err)
	}
	labels := map[string]bool{}
	for _, k := range lib.Knockout {
		labels[k.Label] = true
	}
	if !labels["Group Stage"] || !labels["Final"] {
		t.Errorf("expected group stage and final sections, got %v", labels)
	}
}

func TestStandingsRequiresSeason(t *testing.T) {
	e := engine(t)
	if _, err := e.Standings("brasileirao", 0, ""); err == nil {
		t.Error("expected error when season missing")
	}
}

func TestSearchPlayers(t *testing.T) {
	e := engine(t)
	// Brazilian players exist and sort by overall.
	res, err := e.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 10})
	if err != nil {
		t.Fatalf("SearchPlayers: %v", err)
	}
	if res.Total < 800 {
		t.Errorf("expected ~827 Brazilian players, got %d", res.Total)
	}
	if len(res.Players) != 10 {
		t.Errorf("expected 10 shown, got %d", len(res.Players))
	}
	for i := 1; i < len(res.Players); i++ {
		if res.Players[i].Overall > res.Players[i-1].Overall {
			t.Fatal("not sorted by overall desc")
		}
	}
	if res.Players[0].Nationality != "Brazil" {
		t.Errorf("top player nationality = %q", res.Players[0].Nationality)
	}

	// Club filter with variant spelling.
	gremio, err := e.SearchPlayers(PlayerFilter{Club: "Gremio", Limit: 50})
	if err != nil {
		t.Fatalf("SearchPlayers club: %v", err)
	}
	if gremio.Total < 20 {
		t.Errorf("expected Grêmio players, got %d", gremio.Total)
	}

	// Position group filter.
	att, err := e.SearchPlayers(PlayerFilter{PositionGroup: "att", Nationality: "Brazil", Limit: 200})
	if err != nil {
		t.Fatalf("SearchPlayers att: %v", err)
	}
	if att.Total == 0 {
		t.Error("expected Brazilian attackers")
	}

	// Club absent from the player data must report honestly.
	fla, err := e.SearchPlayers(PlayerFilter{Club: "Flamengo", Limit: 10})
	if err != nil {
		t.Fatalf("SearchPlayers flamengo: %v", err)
	}
	if fla.Total != 0 {
		t.Errorf("expected no Flamengo players in FIFA snapshot, got %d", fla.Total)
	}
	if !strings.Contains(fla.Note, "no players for club") || !strings.Contains(fla.Note, "Grêmio") {
		t.Errorf("expected honest note listing present clubs, got %q", fla.Note)
	}

	// Rating range filter.
	elites, err := e.SearchPlayers(PlayerFilter{MinOverall: 90, Limit: 200})
	if err != nil {
		t.Fatalf("SearchPlayers min: %v", err)
	}
	for _, p := range elites.Players {
		if p.Overall < 90 {
			t.Errorf("player %q overall %d below 90", p.Name, p.Overall)
		}
	}
	if elites.Total == 0 {
		t.Error("expected some 90+ overall players")
	}
}

func TestGetPlayer(t *testing.T) {
	e := engine(t)
	neymar, err := e.GetPlayer("Neymar Jr")
	if err != nil {
		t.Fatalf("GetPlayer: %v", err)
	}
	if neymar.Player.Overall != 92 {
		t.Errorf("Neymar overall = %d, want 92", neymar.Player.Overall)
	}
	if neymar.Player.Nationality != "Brazil" {
		t.Errorf("Neymar nationality = %q", neymar.Player.Nationality)
	}
	if !strings.Contains(neymar.Text(), "Paris Saint-Germain") {
		t.Error("expected club in player text")
	}

	// By FIFA ID.
	byID, err := e.GetPlayer(neymar.Player.ID)
	if err != nil {
		t.Fatalf("GetPlayer by ID: %v", err)
	}
	if byID.Player.Name != neymar.Player.Name {
		t.Errorf("ID lookup returned %q", byID.Player.Name)
	}

	// Cross-file link: a Brazilian club player whose club appears in match data.
	linked, err := e.GetPlayer("Ronald Cabrais") // Grêmio player from the snapshot
	if err == nil {
		if !linked.ClubInMatches {
			t.Errorf("expected Grêmio player club to link to match data")
		}
		if linked.ClubMatches == 0 {
			t.Error("expected club matches > 0")
		}
	}

	// Unknown player must suggest.
	_, err = e.GetPlayer("Zzz Nonexistent Player")
	if err == nil {
		t.Error("expected error for unknown player")
	} else if !strings.Contains(err.Error(), "player") {
		t.Errorf("error should mention player: %v", err)
	}
}

func TestCompetitionStats(t *testing.T) {
	e := engine(t)
	res, err := e.CompetitionStats("brasileirao", 2019)
	if err != nil {
		t.Fatalf("CompetitionStats: %v", err)
	}
	if res.Matches == 0 {
		t.Fatal("expected matches")
	}
	if res.AvgGoalsPerMatch <= 0 || res.AvgGoalsPerMatch > 6 {
		t.Errorf("avg goals per match unrealistic: %f", res.AvgGoalsPerMatch)
	}
	if res.HomeWins+res.Draws+res.AwayWins != res.Matches {
		t.Error("result split inconsistent")
	}
	if len(res.TopScorers) == 0 || res.TopScorers[0].GoalsFor == 0 {
		t.Error("expected top scorers")
	}
	if res.BestHomeRecord == nil || res.BestAwayRecord == nil {
		t.Error("expected best home/away records")
	}
	if res.BiggestWin == nil {
		t.Error("expected biggest win")
	}
	// All-seasons variant.
	all, err := e.CompetitionStats("brasileirao", 0)
	if err != nil {
		t.Fatalf("CompetitionStats all: %v", err)
	}
	if all.Matches <= res.Matches {
		t.Errorf("all-seasons (%d) should exceed single season (%d)", all.Matches, res.Matches)
	}
}

func TestBiggestWins(t *testing.T) {
	e := engine(t)
	res, err := e.BiggestWins("", 10)
	if err != nil {
		t.Fatalf("BiggestWins: %v", err)
	}
	if len(res.Wins) != 10 {
		t.Fatalf("expected 10 wins, got %d", len(res.Wins))
	}
	for i := 1; i < len(res.Wins); i++ {
		if res.Margins[i] > res.Margins[i-1] {
			t.Fatal("wins not sorted by margin desc")
		}
	}
	if res.Margins[0] < 5 {
		t.Errorf("expected at least one 5+ goal margin, top = %d", res.Margins[0])
	}
}

func TestListTeamsAndCompetitions(t *testing.T) {
	e := engine(t)
	teams, err := e.ListTeams("", 20)
	if err != nil {
		t.Fatalf("ListTeams: %v", err)
	}
	if len(teams.Teams) != 20 || teams.Total < 100 {
		t.Errorf("expected many teams, got total=%d shown=%d", teams.Total, len(teams.Teams))
	}
	// Ranked by matches desc.
	for i := 1; i < len(teams.Teams); i++ {
		if teams.Teams[i].Matches > teams.Teams[i-1].Matches {
			t.Fatal("teams not ranked by matches")
		}
	}
	// Competition-filtered listing.
	bra, err := e.ListTeams("Brasileirão", 500)
	if err != nil {
		t.Fatalf("ListTeams comp: %v", err)
	}
	if bra.Total < 20 {
		t.Errorf("expected >=20 Brasileirão teams, got %d", bra.Total)
	}

	comps := e.ListCompetitions()
	if len(comps.Competitions) != 6 {
		t.Errorf("expected 6 competitions, got %d", len(comps.Competitions))
	}
	text := comps.Text()
	for _, want := range []string{"Brasileirão", "Copa do Brasil", "Libertadores"} {
		if !strings.Contains(text, want) {
			t.Errorf("competitions text missing %q", want)
		}
	}
}

func TestQueryPerformanceBudgets(t *testing.T) {
	e := engine(t)
	// Simple lookup < 2s (spec) — measure with huge margin.
	start := time.Now()
	if _, err := e.SearchMatches(MatchFilter{Team: "Flamengo", Season: 2019, Limit: 50}); err != nil {
		t.Fatal(err)
	}
	if d := time.Since(start); d > 2*time.Second {
		t.Errorf("simple lookup took %v (> 2s budget)", d)
	}
	// Aggregate query < 5s (spec).
	start = time.Now()
	if _, err := e.CompetitionStats("brasileirao", 0); err != nil {
		t.Fatal(err)
	}
	if d := time.Since(start); d > 5*time.Second {
		t.Errorf("aggregate query took %v (> 5s budget)", d)
	}
	start = time.Now()
	if _, err := e.Standings("brasileirao", 2019, ""); err != nil {
		t.Fatal(err)
	}
	if d := time.Since(start); d > 5*time.Second {
		t.Errorf("standings took %v (> 5s budget)", d)
	}
}

func TestGraphSummaryText(t *testing.T) {
	e := engine(t)
	text := e.GraphSummaryText()
	for _, want := range []string{"Knowledge graph summary", "HOME_TEAM", "PLAYS_FOR", "Deduplicated fixtures"} {
		if !strings.Contains(text, want) {
			t.Errorf("graph summary missing %q", want)
		}
	}
}
