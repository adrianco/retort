package main

// Scenario tests implementing the BDD approach prescribed by TASK.md:
// each scenario poses one of the specification's sample questions (or an
// equivalent natural-language question) against the real datasets and
// asserts the behaviour the spec promises.
//
// Feature layout mirrors the spec's "Required Capabilities" sections:
//
//	Feature: Match Queries
//	Feature: Team Queries
//	Feature: Player Queries
//	Feature: Competition Queries
//	Feature: Statistical Analysis
//	Feature: Cross-File and Data-Quality Behaviour

import (
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"

	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/graph"
	"brazilian-soccer-mcp/internal/query"
)

var (
	onceSync    sync.Once
	scenEngine  *query.Engine
	scenLoadErr error
)

func scen(t *testing.T) *query.Engine {
	t.Helper()
	onceSync.Do(func() {
		_, thisFile, _, ok := runtime.Caller(0)
		if !ok {
			scenLoadErr = errNoCallerPath{}
			return
		}
		root := filepath.Dir(thisFile)
		ds, err := dataset.LoadAll(filepath.Join(root, "data", "kaggle"))
		if err != nil {
			scenLoadErr = err
			return
		}
		scenEngine = query.NewEngine(ds)
	})
	if scenLoadErr != nil {
		t.Fatalf("dataset load failed: %v", scenLoadErr)
	}
	return scenEngine
}

type errNoCallerPath struct{}

func (errNoCallerPath) Error() string { return "cannot resolve caller path" }

// --- Feature: Match Queries -------------------------------------------------

// Scenario: Find matches between two teams
// ("Show me all Flamengo vs Fluminense matches")
func TestScenarioFlaFluMatches(t *testing.T) {
	e := scen(t)
	res, err := e.HeadToHead("Flamengo", "Fluminense", "", 0)
	if err != nil {
		t.Fatalf("When I search Flamengo vs Fluminense: %v", err)
	}
	if len(res.Matches) == 0 {
		t.Fatal("Then I should receive a list of matches, got none")
	}
	for _, m := range res.Matches {
		// And each match should have date, scores, and competition.
		if m.Date == "" || m.Date == "date unknown" {
			t.Errorf("match without date: %+v", m)
		}
		if m.Competition == "" {
			t.Errorf("match without competition: %+v", m)
		}
	}
	text := res.Text()
	if !strings.Contains(text, "Head-to-head in dataset:") {
		t.Errorf("answer should include the head-to-head tally: %.120s", text)
	}
	if res.WinsA+res.Draws+res.WinsB != len(res.Matches) {
		t.Error("tally must account for every match")
	}
}

// Scenario: Matches by team and season ("What matches did Palmeiras play in 2023?")
func TestScenarioPalmeiras2023(t *testing.T) {
	e := scen(t)
	res, err := e.SearchMatches(query.MatchFilter{Team: "Palmeiras", Season: 2023, Limit: 200})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("expected Palmeiras 2023 matches (BR-Football dataset covers 2023)")
	}
	for _, m := range res.Matches {
		if m.Season != 2023 {
			t.Errorf("expected only 2023 matches, got %d on %s", m.Season, m.Date)
		}
	}
}

// Scenario: Find all Copa do Brasil finals ("Find all Copa do Brasil finals")
func TestScenarioCopaDoBrasilFinals(t *testing.T) {
	e := scen(t)
	res, err := e.SearchMatches(query.MatchFilter{Competition: "copa-do-brasil", Round: "8", Limit: 50})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total < 2 {
		t.Fatalf("expected multiple two-legged finals across 2012-2021, got %d", res.Total)
	}
	for _, m := range res.Matches {
		if m.Round != "8" {
			t.Errorf("expected only final-round matches, got round %q", m.Round)
		}
		if m.Competition != "Copa do Brasil" {
			t.Errorf("expected Copa do Brasil matches, got %q", m.Competition)
		}
	}
}

// Scenario: Simple lookup — recency ("When did Flamengo last play
// Corinthians?" / "What was the score?")
func TestScenarioFlamengoCorinthiansLastMatch(t *testing.T) {
	e := scen(t)
	res, err := e.HeadToHead("Flamengo", "Corinthians", "", 0)
	if err != nil {
		t.Fatalf("head-to-head: %v", err)
	}
	if len(res.Matches) == 0 {
		t.Fatal("expected Flamengo-Corinthians matches in dataset")
	}
	last := res.Matches[len(res.Matches)-1] // chronological order
	// The most recent match must not be older than any other.
	for _, m := range res.Matches {
		if m.Date > last.Date {
			t.Fatalf("matches not chronological: %s after %s", m.Date, last.Date)
		}
	}
	if last.HomeGoals == 0 && last.AwayGoals == 0 && last.HomeTeam == last.AwayTeam {
		t.Error("degenerate match")
	}
	t.Logf("Flamengo last played Corinthians on %s: %s %d-%d %s",
		last.Date, last.HomeTeam, last.HomeGoals, last.AwayGoals, last.AwayTeam)
}

// Scenario: Derby filter ("Show me all derbies in 2023")
func TestScenarioDerbies2023(t *testing.T) {
	e := scen(t)
	res, err := e.SearchMatches(query.MatchFilter{
		DerbyOnly: true, DateFrom: "2023-01-01", DateTo: "2023-12-31", Limit: 200,
	})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("expected 2023 derbies (BR-Football covers 2023 Serie A and Copa do Brasil)")
	}
	for _, m := range res.Matches {
		home, _, err1 := e.ResolveTeam(m.HomeTeam)
		away, _, err2 := e.ResolveTeam(m.AwayTeam)
		if err1 != nil || err2 != nil {
			t.Fatalf("unresolvable derby teams %q vs %q", m.HomeTeam, m.AwayTeam)
		}
		if _, ok := graph.IsDerby(home, away); !ok {
			t.Errorf("non-derby returned in derby filter: %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}
}

// Scenario: Team-name normalisation ("Palmeiras-SP" == "Palmeiras")
func TestScenarioNameVariantsSameResults(t *testing.T) {
	e := scen(t)
	a, err := e.SearchMatches(query.MatchFilter{Team: "Palmeiras-SP", Season: 2022, Limit: 500})
	if err != nil {
		t.Fatalf("search suffixed: %v", err)
	}
	b, err := e.SearchMatches(query.MatchFilter{Team: "Palmeiras", Season: 2022, Limit: 500})
	if err != nil {
		t.Fatalf("search bare: %v", err)
	}
	if a.Total != b.Total {
		t.Errorf("name variants disagree: Palmeiras-SP %d vs Palmeiras %d", a.Total, b.Total)
	}
	// Accented and unaccented forms of the same club must also agree.
	c, err := e.SearchMatches(query.MatchFilter{Team: "Atletico-MG", Season: 2019, Limit: 500})
	if err != nil {
		t.Fatalf("search unaccented: %v", err)
	}
	d, err := e.SearchMatches(query.MatchFilter{Team: "Atlético-MG", Season: 2019, Limit: 500})
	if err != nil {
		t.Fatalf("search accented: %v", err)
	}
	if c.Total != d.Total || c.Total == 0 {
		t.Errorf("accent variants disagree: %d vs %d", c.Total, d.Total)
	}
}

// --- Feature: Team Queries --------------------------------------------------

// Scenario: Get team statistics ("What is Corinthians' home record in 2022?")
func TestScenarioCorinthiansHomeRecord2022(t *testing.T) {
	e := scen(t)
	res, err := e.TeamStats("Corinthians", "brasileirao", 2022, "home")
	if err != nil {
		t.Fatalf("team stats: %v", err)
	}
	// Then I should receive wins, losses, draws, and goals.
	if res.Record.Matches == 0 {
		t.Fatal("expected Corinthians 2022 home matches")
	}
	if res.Record.Wins+res.Record.Draws+res.Record.Losses != res.Record.Matches {
		t.Error("W+D+L must equal matches played")
	}
	text := res.Text()
	for _, want := range []string{"Matches:", "Wins:", "Goals For:", "Win rate:"} {
		if !strings.Contains(text, want) {
			t.Errorf("answer missing %q:\n%s", want, text)
		}
	}
	if strings.Contains(text, "))") {
		t.Errorf("header formatting bug (double parenthesis):\n%s", text)
	}
}

// Scenario: Compare two teams ("Compare Palmeiras and Santos head-to-head")
func TestScenarioPalmeirasSantosH2H(t *testing.T) {
	e := scen(t)
	res, err := e.HeadToHead("Palmeiras", "Santos", "", 0)
	if err != nil {
		t.Fatalf("h2h: %v", err)
	}
	if len(res.Matches) == 0 {
		t.Fatal("expected Palmeiras-Santos matches")
	}
	if res.GoalsA == 0 && res.GoalsB == 0 {
		t.Error("expected goals to be tallied")
	}
}

// Scenario: Relationship query ("What competitions has Palmeiras played in?")
func TestScenarioPalmeirasCompetitions(t *testing.T) {
	e := scen(t)
	res, err := e.TeamStats("Palmeiras", "", 0, "all")
	if err != nil {
		t.Fatalf("team stats: %v", err)
	}
	if len(res.Breakdown) < 3 {
		t.Fatalf("expected Palmeiras in >=3 competitions, got %d", len(res.Breakdown))
	}
	seen := map[string]bool{}
	for _, cb := range res.Breakdown {
		seen[cb.Competition] = true
	}
	for _, want := range []string{"Brasileirão Série A", "Copa do Brasil"} {
		if !seen[want] {
			t.Errorf("expected Palmeiras to have played in %q; breakdown: %v", want, res.Breakdown)
		}
	}
}

// Scenario: Top scorers by team ("Which team scored the most goals in
// Serie A 2023?")
func TestScenarioTopScoringTeamSerieA2023(t *testing.T) {
	e := scen(t)
	res, err := e.CompetitionStats("serie-a", 2023)
	if err != nil {
		t.Fatalf("competition stats: %v", err)
	}
	if len(res.TopScorers) == 0 {
		t.Fatal("expected top scoring teams")
	}
	top := res.TopScorers[0]
	if top.GoalsFor == 0 {
		t.Error("top scorer should have scored")
	}
	for i := 1; i < len(res.TopScorers); i++ {
		if res.TopScorers[i].GoalsFor > top.GoalsFor {
			t.Fatal("top scorers not sorted by goals")
		}
	}
	t.Logf("top scoring team in Serie A 2023: %s with %d goals", top.Display, top.GoalsFor)
}

// --- Feature: Player Queries ------------------------------------------------

// Scenario: Nationality filter ("Find all Brazilian players in the dataset")
func TestScenarioBrazilianPlayers(t *testing.T) {
	e := scen(t)
	res, err := e.SearchPlayers(query.PlayerFilter{Nationality: "Brazil", Limit: 1000})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total < 800 {
		t.Errorf("expected the ~827 Brazilian players of the FIFA snapshot, got %d", res.Total)
	}
	if len(res.Players) == 0 {
		t.Fatal("expected player list")
	}
	if res.Players[0].Nationality != "Brazil" {
		t.Errorf("filter leaked non-Brazilians: %q", res.Players[0].Nationality)
	}
	for i := 1; i < len(res.Players); i++ {
		if res.Players[i].Overall > res.Players[i-1].Overall {
			t.Error("results should be sorted by rating")
		}
	}
}

// Scenario: Club absent from the player data ("Who are the highest-rated
// players at Flamengo?") — the honest answer is a note, not invented players.
func TestScenarioFlamengoPlayersAbsent(t *testing.T) {
	e := scen(t)
	res, err := e.SearchPlayers(query.PlayerFilter{Club: "Flamengo", Limit: 50})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total != 0 {
		t.Errorf("the FIFA snapshot has no Flamengo players; got %d", res.Total)
	}
	if res.Note == "" {
		t.Fatal("expected an explanatory note")
	}
	if !strings.Contains(res.Note, "no players for club") {
		t.Errorf("note should state the absence: %q", res.Note)
	}
	// It should point at clubs that ARE present (Grêmio is in the snapshot).
	if !strings.Contains(res.Note, "Grêmio") {
		t.Errorf("note should list available Brazilian clubs: %q", res.Note)
	}
}

// Scenario: Position + club filter for a club missing from the snapshot
// ("Show me all forwards from São Paulo FC").
func TestScenarioSaoPauloForwardsAbsent(t *testing.T) {
	e := scen(t)
	res, err := e.SearchPlayers(query.PlayerFilter{Club: "São Paulo FC", PositionGroup: "att", Limit: 50})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total != 0 {
		t.Errorf("São Paulo FC is not in the FIFA snapshot; got %d", res.Total)
	}
	if res.Note == "" || !strings.Contains(res.Note, "no players for club") {
		t.Errorf("expected honest absence note, got %q", res.Note)
	}
}

// Scenario: Player by name ("Who is Neymar Jr?")
func TestScenarioNeymar(t *testing.T) {
	e := scen(t)
	res, err := e.GetPlayer("Neymar Jr")
	if err != nil {
		t.Fatalf("get player: %v", err)
	}
	if res.Player.Nationality != "Brazil" {
		t.Errorf("Neymar nationality = %q", res.Player.Nationality)
	}
	if res.Player.Overall < 90 {
		t.Errorf("Neymar overall = %d, expected a 90+ rating", res.Player.Overall)
	}
	text := res.Text()
	if !strings.Contains(text, "Club:") {
		t.Error("player card should include the club")
	}
}

// Scenario: Player lookup with suggestions ("Who is Gabriel Barbosa?" —
// not present in this FIFA snapshot; the server must suggest near matches
// rather than fabricate an answer).
func TestScenarioGabrielBarbosaSuggestions(t *testing.T) {
	e := scen(t)
	_, err := e.GetPlayer("Gabriel Barbosa")
	if err == nil {
		t.Log("Gabriel Barbosa found in snapshot")
		return
	}
	if !strings.Contains(err.Error(), "closest matches") && !strings.Contains(err.Error(), "player") {
		t.Errorf("error should guide the caller: %v", err)
	}
	// A player who IS in the snapshot must resolve.
	gj, err2 := e.GetPlayer("Gabriel Jesus")
	if err2 != nil {
		t.Fatalf("Gabriel Jesus should be in the FIFA snapshot: %v", err2)
	}
	if gj.Player.Nationality != "Brazil" {
		t.Errorf("Gabriel Jesus nationality = %q", gj.Player.Nationality)
	}
}

// Scenario: Cross-file relationship ("Which players play for Grêmio?" —
// FIFA club data linked to match data).
func TestScenarioGremioPlayersLinkToMatches(t *testing.T) {
	e := scen(t)
	res, err := e.SearchPlayers(query.PlayerFilter{Club: "Grêmio", Limit: 100})
	if err != nil {
		t.Fatalf("search: %v", err)
	}
	if res.Total == 0 {
		t.Fatal("Grêmio has players in the FIFA snapshot")
	}
	// Cross-file: the club must also appear in the match data.
	detail, err := e.GetPlayer(res.Players[0].Name)
	if err != nil {
		t.Fatalf("get player: %v", err)
	}
	if !detail.ClubInMatches {
		t.Error("Grêmio club key should link to match data (cross-file query)")
	}
	if detail.ClubMatches == 0 {
		t.Error("expected Grêmio matches > 0")
	}
}

// --- Feature: Competition Queries -------------------------------------------

// Scenario: Season champion ("Who won the 2019 Brasileirão?")
func TestScenario2019Champion(t *testing.T) {
	e := scen(t)
	res, err := e.Standings("brasileirao", 2019, "")
	if err != nil {
		t.Fatalf("standings: %v", err)
	}
	if res.Format != "league" || len(res.Rows) == 0 {
		t.Fatalf("expected a league table, got format %q", res.Format)
	}
	// The specification's own example: Flamengo top with 90 points.
	if res.Rows[0].Team != "Flamengo" || res.Rows[0].Points != 90 {
		t.Errorf("champion = %s (%d pts), want Flamengo (90 pts)", res.Rows[0].Team, res.Rows[0].Points)
	}
	if res.Rows[0].Wins != 28 || res.Rows[0].Draws != 6 || res.Rows[0].Losses != 4 {
		t.Errorf("Flamengo 2019 record = %d-%d-%d, want 28-6-4", res.Rows[0].Wins, res.Rows[0].Draws, res.Rows[0].Losses)
	}
	// Santos and Palmeiras next, per the spec example.
	if res.Rows[1].Team != "Santos" || res.Rows[1].Points != 74 {
		t.Errorf("2nd = %s (%d), want Santos (74)", res.Rows[1].Team, res.Rows[1].Points)
	}
	if res.Rows[2].Team != "Palmeiras" || res.Rows[2].Points != 74 {
		t.Errorf("3rd = %s (%d), want Palmeiras (74)", res.Rows[2].Team, res.Rows[2].Points)
	}
}

// Scenario: Knockout bracket ("Show the 2018 Copa Libertadores bracket")
func TestScenarioLibertadores2018Bracket(t *testing.T) {
	e := scen(t)
	res, err := e.Standings("libertadores", 2018, "")
	if err != nil {
		t.Fatalf("standings: %v", err)
	}
	if res.Format != "knockout" {
		t.Fatalf("expected knockout format, got %q", res.Format)
	}
	labels := map[string]bool{}
	for _, k := range res.Knockout {
		labels[k.Label] = true
		if k.Matches == 0 {
			t.Errorf("section %q has no matches", k.Label)
		}
	}
	if !labels["Group Stage"] {
		t.Errorf("expected a Group Stage section, got %v", labels)
	}
	if !labels["Final"] {
		t.Errorf("expected a Final section, got %v", labels)
	}
}

// Scenario: Relegation ("Which teams were relegated in 2020?") — the dataset
// does not track relegation, so the server must say so and still provide the
// table the question can be answered from.
func TestScenarioRelegation2020Honest(t *testing.T) {
	e := scen(t)
	res, err := e.Standings("brasileirao", 2020, "")
	if err != nil {
		t.Fatalf("standings: %v", err)
	}
	if len(res.Rows) == 0 {
		t.Fatal("expected the 2020 table")
	}
	text := res.Text()
	if !strings.Contains(text, "relegation") {
		t.Errorf("answer should disclose that relegation is not tracked:\n%.200s", text)
	}
	// Bottom of the table is still derivable for the caller.
	bottom := res.Rows[len(res.Rows)-1]
	if bottom.Pos != len(res.Rows) {
		t.Errorf("bottom row position = %d, want %d", bottom.Pos, len(res.Rows))
	}
}

// Scenario: Competition resolution with accents ("Brasileirão" == "brasileirao")
func TestScenarioAccentedCompetition(t *testing.T) {
	e := scen(t)
	a, err := e.Standings("Brasileirão", 2019, "")
	if err != nil {
		t.Fatalf("standings accented: %v", err)
	}
	b, err := e.Standings("brasileirao", 2019, "")
	if err != nil {
		t.Fatalf("standings plain: %v", err)
	}
	if len(a.Rows) != len(b.Rows) || a.Rows[0].Points != b.Rows[0].Points {
		t.Error("accented and plain competition names must resolve identically")
	}
}

// --- Feature: Statistical Analysis ------------------------------------------

// Scenario: Averages ("What's the average goals per match in the Brasileirão?")
func TestScenarioAverageGoals(t *testing.T) {
	e := scen(t)
	res, err := e.CompetitionStats("brasileirao", 0)
	if err != nil {
		t.Fatalf("stats: %v", err)
	}
	if res.AvgGoalsPerMatch < 1.5 || res.AvgGoalsPerMatch > 4.0 {
		t.Errorf("average goals per match unrealistic: %.2f", res.AvgGoalsPerMatch)
	}
	if res.HomeWins+res.Draws+res.AwayWins != res.Matches {
		t.Error("result split inconsistent")
	}
	text := res.Text()
	if !strings.Contains(text, "Average goals per match") {
		t.Errorf("answer should state the average: %.150s", text)
	}
	if !strings.Contains(text, "Home wins") {
		t.Errorf("answer should state the home win rate: %.150s", text)
	}
}

// Scenario: Best home record ("Which team has the best home record?")
func TestScenarioBestHomeRecord(t *testing.T) {
	e := scen(t)
	res, err := e.CompetitionStats("brasileirao", 2019)
	if err != nil {
		t.Fatalf("stats: %v", err)
	}
	if res.BestHomeRecord == nil {
		t.Fatal("expected a best home record")
	}
	if res.BestHomeRecord.HomeWins <= 0 {
		t.Error("best home record should have wins")
	}
	text := res.Text()
	if !strings.Contains(text, "Best home record") {
		t.Errorf("answer should name the best home team: %.150s", text)
	}
}

// Scenario: Biggest wins ("Show me the biggest wins in the dataset")
func TestScenarioBiggestWins(t *testing.T) {
	e := scen(t)
	res, err := e.BiggestWins("", 10)
	if err != nil {
		t.Fatalf("biggest wins: %v", err)
	}
	if len(res.Wins) == 0 || len(res.Wins) != len(res.Margins) {
		t.Fatalf("wins/margins length mismatch: %d vs %d", len(res.Wins), len(res.Margins))
	}
	if res.Margins[0] < 5 {
		t.Errorf("expected at least one 5+ goal margin, top = %d", res.Margins[0])
	}
	for i := 1; i < len(res.Margins); i++ {
		if res.Margins[i] > res.Margins[i-1] {
			t.Fatal("not sorted by margin")
		}
	}
	if !strings.Contains(res.Text(), "Biggest victories") {
		t.Errorf("answer header wrong: %.80s", res.Text())
	}
}

// Scenario: Season comparison ("Compare the 2018 and 2019 seasons")
func TestScenarioCompare20182019(t *testing.T) {
	e := scen(t)
	r18, err := e.CompetitionStats("brasileirao", 2018)
	if err != nil {
		t.Fatalf("2018: %v", err)
	}
	r19, err := e.CompetitionStats("brasileirao", 2019)
	if err != nil {
		t.Fatalf("2019: %v", err)
	}
	if r18.Matches == 0 || r19.Matches == 0 {
		t.Fatal("expected matches in both seasons")
	}
	// Both seasons should be broadly comparable (same competition format).
	if diff := r18.AvgGoalsPerMatch - r19.AvgGoalsPerMatch; diff > 1.5 || diff < -1.5 {
		t.Errorf("season averages diverge implausibly: %.2f vs %.2f", r18.AvgGoalsPerMatch, r19.AvgGoalsPerMatch)
	}
}

// --- Feature: Cross-File and Data-Quality Behaviour -------------------------

// Scenario: All six CSV files are loadable and queryable.
func TestScenarioAllSixFilesLoaded(t *testing.T) {
	e := scen(t)
	ds := e.DS
	if len(ds.Reports) != 6 {
		t.Errorf("expected 6 file reports, got %d", len(ds.Reports))
	}
	seen := map[string]bool{}
	for _, rep := range ds.Reports {
		base := filepath.Base(rep.Path)
		seen[base] = true
		if rep.RowsRead == 0 {
			t.Errorf("%s: no rows read", base)
		}
	}
	for _, want := range []string{
		"Brasileirao_Matches.csv",
		"Brazilian_Cup_Matches.csv",
		"Libertadores_Matches.csv",
		"BR-Football-Dataset.csv",
		"novo_campeonato_brasileiro.csv",
		"fifa_data.csv",
	} {
		if !seen[want] {
			t.Errorf("file %s was not loaded", want)
		}
	}
	if len(ds.Players) < 18000 {
		t.Errorf("expected the full FIFA player table, got %d", len(ds.Players))
	}
	if len(ds.Matches) < 20000 {
		t.Errorf("expected >20k deduplicated matches, got %d", len(ds.Matches))
	}
	if ds.DedupRemoved() == 0 {
		t.Error("expected cross-file deduplication to remove duplicates")
	}
}

// Scenario: Brazilian date formats ("29/03/2003" and ISO agree).
func TestScenarioBrazilianDateFormats(t *testing.T) {
	e := scen(t)
	iso, err := e.SearchMatches(query.MatchFilter{
		Competition: "brasileirao", Season: 2003, DateFrom: "2003-03-01", DateTo: "2003-03-31", Limit: 100,
	})
	if err != nil {
		t.Fatalf("ISO search: %v", err)
	}
	br, err := e.SearchMatches(query.MatchFilter{
		Competition: "brasileirao", Season: 2003, DateFrom: "01/03/2003", DateTo: "31/03/2003", Limit: 100,
	})
	if err != nil {
		t.Fatalf("BR search: %v", err)
	}
	if iso.Total != br.Total {
		t.Errorf("date-format disagreement: ISO %d vs BR %d", iso.Total, br.Total)
	}
	if iso.Total == 0 {
		t.Error("expected March 2003 matches from the historical dataset")
	}
}

// Scenario: Duplicate fixtures across overlapping files are deduplicated,
// and the answer says which sources a match appears in.
func TestScenarioDedupTransparent(t *testing.T) {
	e := scen(t)
	ds := e.DS
	// Find a match recorded in two source files (2012-2019 overlap).
	found := false
	for _, m := range ds.Matches {
		if len(m.AlsoIn) > 0 {
			found = true
			break
		}
	}
	if !found {
		t.Error("expected at least one match with multiple sources recorded")
	}
	// The 2019 Brasileirão standings must be computed from the deduplicated
	// union: exactly 380 fixtures (20 teams x 38 rounds), not the raw 760
	// records the two overlapping files contain.
	res, err := e.Standings("brasileirao", 2019, "")
	if err != nil {
		t.Fatalf("standings: %v", err)
	}
	if res.Matches != 380 {
		t.Errorf("2019 Brasileirão should have 380 deduplicated matches, got %d", res.Matches)
	}
}

// Scenario: Distinct clubs sharing a name stay distinct
// (Botafogo-RJ vs Botafogo-PB vs Botafogo-SP).
func TestScenarioSameNameClubsDistinct(t *testing.T) {
	e := scen(t)
	keys := map[string]bool{}
	for _, q := range []string{"Botafogo-RJ", "Botafogo-PB", "Botafogo-SP"} {
		k, _, err := e.ResolveTeam(q)
		if err != nil {
			t.Fatalf("resolve %q: %v", q, err)
		}
		keys[k] = true
	}
	if len(keys) != 3 {
		t.Errorf("expected 3 distinct Botafogo clubs, got %v", keys)
	}
	// Flamengo-RJ must not merge with Flamengo-PI.
	rj, _, err1 := e.ResolveTeam("Flamengo-RJ")
	pi, _, err2 := e.ResolveTeam("Flamengo-PI")
	if err1 != nil || err2 != nil {
		t.Fatalf("resolve Flamengo variants: %v %v", err1, err2)
	}
	if rj == pi {
		t.Error("Flamengo-RJ and Flamengo-PI must stay distinct")
	}
}
