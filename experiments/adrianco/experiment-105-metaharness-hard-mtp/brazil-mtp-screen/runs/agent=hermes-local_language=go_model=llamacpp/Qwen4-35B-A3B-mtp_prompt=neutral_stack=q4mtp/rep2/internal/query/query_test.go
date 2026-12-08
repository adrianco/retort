package query

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"brazilian-soccer-mcp/internal/store"
	"brazilian-soccer-mcp/internal/textutil"
)

var testEngine *Engine

func TestMain(m *testing.M) {
	dir, err := findDataDir()
	if err != nil {
		// No datasets: run anyway; integration tests skip themselves.
		os.Exit(m.Run())
	}
	st, err := store.NewStore(dir)
	if err != nil {
		os.Exit(1)
	}
	testEngine = New(st)
	os.Exit(m.Run())
}

func findDataDir() (string, error) {
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for i := 0; i < 10; i++ {
		candidate := filepath.Join(dir, "data", "kaggle")
		if fi, err := os.Stat(filepath.Join(candidate, "Brasileirao_Matches.csv")); err == nil && !fi.IsDir() {
			return candidate, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	return "", os.ErrNotExist
}

func eng(t *testing.T) *Engine {
	t.Helper()
	if testEngine == nil {
		t.Skip("data/kaggle datasets not found; skipping integration test")
	}
	return testEngine
}

// ---------------------------------------------------------------------------
// Standings — the spec's worked example
// ---------------------------------------------------------------------------

func TestStandings2019Brasileirao(t *testing.T) {
	e := eng(t)
	res, err := e.Standings("Brasileirao", "2019")
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if res.Source != "Brasileirao_Matches.csv" {
		t.Errorf("primary source = %s, want Brasileirao_Matches.csv", res.Source)
	}
	if len(res.Rows) != 20 {
		t.Errorf("%d rows, want 20 teams", len(res.Rows))
	}
	if len(res.Rows) == 0 {
		return
	}
	top := res.Rows[0]
	if top.Team != "Flamengo-RJ" || top.Points != 90 || top.Wins != 28 || top.Draws != 6 || top.Losses != 4 ||
		top.GoalsFor != 86 || top.GoalsAgainst != 37 || !top.Champion {
		t.Errorf("champion row = %+v, want Flamengo-RJ 90 pts (28W 6D 4L, GF86 GA37)", top)
	}
	// Santos and Palmeiras both on 74; Santos ahead on wins (22 vs 21).
	if len(res.Rows) < 3 {
		t.Fatal("table too short")
	}
	second, third := res.Rows[1], res.Rows[2]
	if second.Team != "Santos-SP" || second.Points != 74 || second.Wins != 22 {
		t.Errorf("2nd = %+v, want Santos-SP 74 pts 22W", second)
	}
	if third.Team != "Palmeiras-SP" || third.Points != 74 || third.Wins != 21 {
		t.Errorf("3rd = %+v, want Palmeiras-SP 74 pts 21W", third)
	}
	// Points must be non-increasing down the table.
	for i := 1; i < len(res.Rows); i++ {
		if res.Rows[i].Points > res.Rows[i-1].Points {
			t.Fatalf("table not sorted at row %d: %+v after %+v", i, res.Rows[i], res.Rows[i-1])
		}
	}
	// The note must disclose the independent alternative sources.
	if !strings.Contains(res.Note, "independent") || !strings.Contains(res.Note, "novo_campeonato_brasileiro.csv") {
		t.Errorf("note lacks independent-source disclosure: %q", res.Note)
	}
	altSources := map[string]bool{}
	for _, a := range res.Alternatives {
		altSources[a.Source] = true
	}
	if !altSources["novo_campeonato_brasileiro.csv"] || !altSources["BR-Football-Dataset.csv"] {
		t.Errorf("alternatives = %v, want novo + BR-Football", res.Alternatives)
	}
}

func TestStandings2018Champion(t *testing.T) {
	e := eng(t)
	res, err := e.Standings("Brasileirão Série A", "2018") // accent-insensitive competition name
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if res.Rows[0].Team != "Palmeiras-SP" || res.Rows[0].Points != 80 {
		t.Errorf("2018 champion = %+v, want Palmeiras-SP 80 pts", res.Rows[0])
	}
}

func TestStandingsErrors(t *testing.T) {
	e := eng(t)
	if _, err := e.Standings("Copa do Brasil", "2018"); err == nil {
		t.Error("standings for a knockout cup should fail")
	} else if !strings.Contains(err.Error(), "knockout") && !strings.Contains(err.Error(), "cup_summary") {
		t.Errorf("cup error unhelpful: %v", err)
	}
	if _, err := e.Standings("Brasileirao", "1999"); err == nil {
		t.Error("standings for a season with no data should fail")
	} else if !strings.Contains(err.Error(), "available seasons") {
		t.Errorf("season error should list available seasons: %v", err)
	}
	if _, err := e.Standings("Atlantis League", "2019"); err == nil {
		t.Error("unknown competition should fail")
	}
	if _, err := e.Standings("Brasileirao", "not-a-year"); err == nil {
		t.Error("invalid season should fail")
	}
}

// ---------------------------------------------------------------------------
// Head-to-head
// ---------------------------------------------------------------------------

func TestHeadToHeadFlaFlu(t *testing.T) {
	e := eng(t)
	res, err := e.HeadToHead(H2HParams{TeamA: "Flamengo", TeamB: "Fluminense"})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	s := res.Summary
	if s.Total != 77 {
		t.Errorf("Fla-Flu total = %d, want 77 (all sources)", s.Total)
	}
	if s.AWins+s.BWins+s.Draws != s.Total {
		t.Errorf("W+D+L (%d+%d+%d) != total %d", s.AWins, s.BWins, s.Draws, s.Total)
	}
	if s.AWins != 31 || s.BWins != 25 || s.Draws != 21 {
		t.Errorf("record = %dW %dD %dL, want 31W 21D 25L", s.AWins, s.Draws, s.BWins)
	}
	if s.AGoals != 109 || s.BGoals != 87 {
		t.Errorf("goals = %d-%d, want 109-87", s.AGoals, s.BGoals)
	}
	if s.FirstMeeting != "2003-04-13" || s.LastMeeting != "2023-11-11" {
		t.Errorf("first/last meeting = %s / %s, want 2003-04-13 / 2023-11-11", s.FirstMeeting, s.LastMeeting)
	}
	if res.Total != 77 || res.Shown > 77 {
		t.Errorf("listed %d/%d matches, want all 77 by default", res.Shown, res.Total)
	}
}

func TestHeadToHeadSameTeam(t *testing.T) {
	e := eng(t)
	res, err := e.HeadToHead(H2HParams{TeamA: "Flamengo", TeamB: "Flamengo"})
	if err != nil {
		t.Fatalf("same-team H2H should be handled gracefully: %v", err)
	}
	if res.Summary.Total != 0 {
		t.Errorf("same-team H2H total = %d, want 0", res.Summary.Total)
	}
}

func TestHeadToHeadUnknownTeam(t *testing.T) {
	e := eng(t)
	_, err := e.HeadToHead(H2HParams{TeamA: "Atlantis United", TeamB: "Fluminense"})
	if err == nil {
		t.Error("H2H with an unresolvable team should fail or report not-found")
	}
}

func TestHeadToHeadSourceScoped(t *testing.T) {
	e := eng(t)
	res, err := e.HeadToHead(H2HParams{TeamA: "Flamengo", TeamB: "Fluminense", Source: "Brasileirao_Matches"})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	// The bras file alone records 22 Fla-Flu meetings (2012-2022).
	if res.Summary.Total != 22 {
		t.Errorf("bras-only Fla-Flu = %d, want 22", res.Summary.Total)
	}
	for _, mv := range res.Matches {
		if mv.Source != "Brasileirao_Matches.csv" {
			t.Errorf("match from unexpected source %s", mv.Source)
		}
	}
}

// ---------------------------------------------------------------------------
// Team stats
// ---------------------------------------------------------------------------

func TestTeamStatsCorinthians2022Home(t *testing.T) {
	e := eng(t)
	res, err := e.TeamStats(TeamStatsParams{Team: "Corinthians", Competition: "Brasileirao", Season: 2022, Venue: "home"})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	// Scope narrows to the primary source instead of double-counting the
	// independent file that also records 2022 Série A.
	if res.Matches != 19 {
		t.Errorf("Corinthians 2022 home matches = %d, want 19 (one source's season)", res.Matches)
	}
	if res.Impaired != 4 {
		t.Errorf("impaired = %d, want 4 (NA-score rows excluded from results)", res.Impaired)
	}
	if res.Wins != 10 || res.Draws != 4 || res.Losses != 1 {
		t.Errorf("record = %dW %dD %dL, want 10W 4D 1L", res.Wins, res.Draws, res.Losses)
	}
	if res.GoalsFor != 21 || res.GoalsAgainst != 7 {
		t.Errorf("goals = %d-%d, want 21-7", res.GoalsFor, res.GoalsAgainst)
	}
	if res.Home.Matches != 15 || res.Away.Matches != 0 {
		t.Errorf("home/away split = %d/%d, want 15/0 (venue=home)", res.Home.Matches, res.Away.Matches)
	}
	if !strings.Contains(res.Note, "Brasileirao_Matches.csv") || !strings.Contains(res.Note, "BR-Football") {
		t.Errorf("note should name the source used and the alternative: %q", res.Note)
	}
}

func TestTeamStatsAtleticoNotOverMatched(t *testing.T) {
	e := eng(t)
	// "Atletico Mineiro" must not aggregate Atlético-GO / Atlético-PR records.
	tr := e.ResolveTeam("Atletico Mineiro")
	if !tr.Found || tr.Keys.Base != "atletico mineiro" {
		t.Fatalf("ResolveTeam(Atletico Mineiro) = %+v", tr)
	}
	// Query keys must NOT carry the family root (that would pull in GO/PR).
	goKeys := textutil.NormalizeTeam("Atletico-GO").WithFamily().Keys
	if textutil.KeysIntersect(tr.Keys.Keys, goKeys) {
		t.Errorf("Atletico Mineiro query keys %v intersect Atlético-GO keys %v", tr.Keys.Keys, goKeys)
	}
	// Every match the specific query resolves to genuinely involves the club.
	st := e.Store()
	for _, id := range tr.MatchIDs {
		m := &st.Matches[id]
		if !textutil.KeysIntersect(m.HomeKeys, tr.Keys.Keys) &&
			!textutil.KeysIntersect(m.AwayKeys, tr.Keys.Keys) {
			t.Errorf("match %d (%s vs %s) matched 'Atletico Mineiro' without that club on either side",
				id, m.HomeTeam, m.AwayTeam)
		}
	}
	// The ambiguous short name finds the whole family: every match of the
	// specific query is also found by the ambiguous one.
	amb := e.ResolveTeam("Atletico")
	if !amb.Found {
		t.Fatal("ResolveTeam(Atletico) found nothing")
	}
	inAmb := map[int]bool{}
	for _, id := range amb.MatchIDs {
		inAmb[id] = true
	}
	for _, id := range tr.MatchIDs {
		if !inAmb[id] {
			t.Errorf("Atlético-MG match %d missing from the ambiguous 'Atletico' resolution", id)
		}
	}
}

func TestTeamStatsUnknownTeam(t *testing.T) {
	e := eng(t)
	res, err := e.TeamStats(TeamStatsParams{Team: "Atlantis United FC"})
	if err != nil {
		t.Fatalf("unknown team should be a soft result: %v", err)
	}
	if res.Matches != 0 || res.Note == "" {
		t.Errorf("expected empty result with note, got %+v", res)
	}
}

func TestTeamStatsRequiresTeam(t *testing.T) {
	e := eng(t)
	if _, err := e.TeamStats(TeamStatsParams{}); err == nil {
		t.Error("empty team should fail")
	}
}

// ---------------------------------------------------------------------------
// Match search & rivalries
// ---------------------------------------------------------------------------

func TestSearchMatchesFlamengo2019(t *testing.T) {
	e := eng(t)
	res := e.SearchMatches(SearchMatchesParams{Team: "Flamengo", Competition: "Brasileirao", Season: 2019, Limit: 3})
	// Three independent files each record 38 Flamengo league matches in 2019.
	if res.Total != 114 {
		t.Errorf("total = %d, want 114 (3 sources × 38)", res.Total)
	}
	if res.Shown != 3 || len(res.Matches) != 3 {
		t.Errorf("shown = %d, want 3", res.Shown)
	}
	for _, m := range res.Matches {
		if m.Season != 2019 {
			t.Errorf("match outside season filter: %+v", m)
		}
		if !strings.Contains(strings.ToLower(m.HomeTeam+m.AwayTeam), "flamengo") {
			t.Errorf("match without Flamengo: %+v", m)
		}
	}
	// Most recent first.
	if len(res.Matches) == 2 && res.Matches[0].Date < res.Matches[1].Date {
		t.Error("matches not sorted most-recent-first")
	}
}

func TestSearchMatchesDateRange(t *testing.T) {
	e := eng(t)
	res := e.SearchMatches(SearchMatchesParams{Team: "Santos", DateFrom: "2019-01-01", DateTo: "2019-12-31", Limit: 500})
	if res.Total == 0 {
		t.Fatal("no Santos matches in 2019")
	}
	for _, m := range res.Matches {
		if m.Date < "2019-01-01" || m.Date > "2019-12-31" {
			t.Errorf("match outside date range: %s %+v", m.Date, m)
		}
	}
}

func TestSearchMatchesMissingScoreFlagged(t *testing.T) {
	e := eng(t)
	// The bras file has 82 "NA"-score rows; searching without a season must
	// surface at least one with GoalsValid=false and score "?-?".
	res := e.SearchMatches(SearchMatchesParams{Competition: "Brasileirao", Source: "Brasileirao_Matches", Limit: 500})
	found := false
	for _, m := range res.Matches {
		if !m.GoalsValid {
			found = true
			if m.Score != "?" {
				t.Errorf("impaired match score = %q, want ?", m.Score)
			}
		}
	}
	if !found {
		t.Error("expected at least one impaired (NA-score) match in results")
	}
}

func TestRivalries(t *testing.T) {
	e := eng(t)
	rivals := e.ListRivalries()
	byID := map[string]Rivalry{}
	for _, r := range rivals {
		byID[r.ID] = r
	}
	for _, id := range []string{"fla-flu", "milhoes", "vovo", "multidoes", "choque-rei", "majestoso", "grenal"} {
		r, ok := byID[id]
		if !ok {
			t.Errorf("rivalry %q not listed", id)
			continue
		}
		if r.Matches <= 0 {
			t.Errorf("rivalry %s has no matches counted", id)
		}
	}
	if byID["fla-flu"].Matches != 77 {
		t.Errorf("fla-flu matches = %d, want 77", byID["fla-flu"].Matches)
	}
	if byID["grenal"].Matches != 66 {
		t.Errorf("grenal matches = %d, want 66", byID["grenal"].Matches)
	}
}

func TestResolveRivalry(t *testing.T) {
	e := eng(t)
	for _, q := range []string{"fla-flu", "FLA-FLU", "Fla-Flu"} {
		if _, ok := e.ResolveRivalry(q); !ok {
			t.Errorf("ResolveRivalry(%q) failed", q)
		}
	}
	if _, ok := e.ResolveRivalry("grenal"); !ok {
		t.Error("ResolveRivalry(grenal) failed")
	}
	if _, ok := e.ResolveRivalry("choque-rei"); !ok {
		t.Error("ResolveRivalry(choque-rei) failed")
	}
	if _, ok := e.ResolveRivalry("not-a-derby"); ok {
		t.Error("ResolveRivalry accepted nonsense")
	}
}

func TestDerbyMatches(t *testing.T) {
	e := eng(t)
	res := e.DerbyMatches(DerbyMatchesParams{Rivalry: "fla-flu", Limit: 500})
	if res.Total != 77 {
		t.Errorf("derby total = %d, want 77", res.Total)
	}
	for _, m := range res.Matches {
		both := strings.ToLower(m.HomeTeam) + " " + strings.ToLower(m.AwayTeam)
		if !strings.Contains(both, "flamengo") || !strings.Contains(both, "fluminense") {
			t.Errorf("non-derby match in fla-flu results: %+v", m)
		}
	}
}

// ---------------------------------------------------------------------------
// Cup summaries
// ---------------------------------------------------------------------------

func TestCupSummaryLibertadores2018(t *testing.T) {
	e := eng(t)
	res, err := e.CupSummary("Libertadores", 2018)
	if err != nil {
		t.Fatalf("CupSummary: %v", err)
	}
	wantPhases := map[string]int{"group stage": 96, "round of 16": 16, "quarterfinals": 8, "semifinals": 4, "final": 2}
	got := map[string]int{}
	var finalPhase *CupPhase
	for i := range res.Phases {
		got[res.Phases[i].Phase] = res.Phases[i].Matches
		if res.Phases[i].Final {
			finalPhase = &res.Phases[i]
		}
	}
	for phase, want := range wantPhases {
		if got[phase] != want {
			t.Errorf("phase %q = %d matches, want %d (phases: %v)", phase, got[phase], want, got)
		}
	}
	if finalPhase == nil || len(finalPhase.Fixtures) != 2 {
		t.Error("final phase should list 2 fixtures")
	}
	if res.Champion != "River Plate (aggregate 5-3)" {
		t.Errorf("champion = %q, want %q", res.Champion, "River Plate (aggregate 5-3)")
	}
}

func TestCupSummaryCopaDoBrasil2018(t *testing.T) {
	e := eng(t)
	res, err := e.CupSummary("Copa do Brasil", 2018)
	if err != nil {
		t.Fatalf("CupSummary: %v", err)
	}
	if res.Source != "Brazilian_Cup_Matches.csv" {
		t.Errorf("source = %s, want Brazilian_Cup_Matches.csv", res.Source)
	}
	if res.Champion != "Cruzeiro (aggregate 3-1)" {
		t.Errorf("champion = %q, want %q", res.Champion, "Cruzeiro (aggregate 3-1)")
	}
	// Rounds 1..8 with the deepest round flagged as the final phase.
	rounds := map[string]int{}
	sawFinal := false
	for _, p := range res.Phases {
		rounds[p.Phase] = p.Matches
		if p.Final {
			sawFinal = true
			if p.Matches != 2 {
				t.Errorf("final phase has %d matches, want 2 (two-legged final)", p.Matches)
			}
		}
	}
	if !sawFinal {
		t.Error("no phase flagged as final")
	}
	if rounds["Round 1"] != 40 || rounds["Round 8"] != 2 {
		t.Errorf("round counts = %v, want Round1=40 Round8=2", rounds)
	}
}

func TestCupSummaryUnknownSeason(t *testing.T) {
	e := eng(t)
	if _, err := e.CupSummary("Libertadores", 1990); err == nil {
		t.Error("cup summary for a season with no data should fail")
	}
}

// ---------------------------------------------------------------------------
// Competition analytics
// ---------------------------------------------------------------------------

func TestCompetitionStatsBrasileirao2019(t *testing.T) {
	e := eng(t)
	res, err := e.CompetitionStats(CompetitionStatsParams{Competition: "Brasileirao", Season: 2019})
	if err != nil {
		t.Fatalf("CompetitionStats: %v", err)
	}
	// All three files record 2019 Série A: 380 + 380 + 380.
	if res.Matches != 1140 {
		t.Errorf("matches = %d, want 1140 (3 independent files × 380)", res.Matches)
	}
	valid := res.Matches - res.ImpairedMatches
	if res.HomeWins+res.Draws+res.AwayWins != valid {
		t.Errorf("W+D+L (%d) != valid matches (%d)", res.HomeWins+res.Draws+res.AwayWins, valid)
	}
	if res.AvgGoalsPerMatch <= 0 || res.AvgGoalsPerMatch > 10 {
		t.Errorf("avg goals per match implausible: %f", res.AvgGoalsPerMatch)
	}
	if len(res.TopTeams) == 0 || len(res.TopTeams) > 5 {
		t.Errorf("top teams = %d, want ≤5", len(res.TopTeams))
	}
	if len(res.BiggestWins) == 0 {
		t.Error("no biggest wins reported")
	}
}

func TestCompetitionStatsBestVenueRecords(t *testing.T) {
	e := eng(t)
	res, err := e.CompetitionStats(CompetitionStatsParams{
		Competition: "Brasileirao", Season: 2019,
	})
	if err != nil {
		t.Fatalf("CompetitionStats: %v", err)
	}
	if len(res.BestHome) == 0 || len(res.BestAway) == 0 {
		t.Fatalf("no venue records computed: %+v", res)
	}
	// Every ranked row must be internally consistent.
	for _, v := range append(append([]VenueRecord{}, res.BestHome...), res.BestAway...) {
		if v.Wins+v.Draws+v.Losses != v.Matches {
			t.Errorf("%s: %dW+%dD+%dL != %d matches", v.Team, v.Wins, v.Draws, v.Losses, v.Matches)
		}
		if v.WinRate < 0 || v.WinRate > 100 {
			t.Errorf("%s: win rate %.1f out of range", v.Team, v.WinRate)
		}
	}
	// Win rates must be non-increasing down the ranking.
	for i := 1; i < len(res.BestHome); i++ {
		if res.BestHome[i].WinRate > res.BestHome[i-1].WinRate {
			t.Errorf("home ranking not sorted: %d (%.1f) after %d (%.1f)",
				i, res.BestHome[i].WinRate, i-1, res.BestHome[i-1].WinRate)
		}
	}
	t.Logf("best 2019 home records: %v", res.BestHome[:2])
	t.Logf("best 2019 away records: %v", res.BestAway[:2])
}

func TestCompareSeasons(t *testing.T) {
	e := eng(t)
	res, err := e.CompareSeasons("Brasileirao", 2018, 2019)
	if err != nil {
		t.Fatalf("CompareSeasons: %v", err)
	}
	if len(res.Seasons) != 2 {
		t.Fatalf(" Seasons = %d, want 2", len(res.Seasons))
	}
	a, b := res.Seasons[0], res.Seasons[1]
	if a.Season != 2018 || b.Season != 2019 {
		t.Fatalf("season order = %d,%d want 2018,2019", a.Season, b.Season)
	}
	if !strings.Contains(a.Champion, "Palmeiras") || a.ChampionPoints != 80 {
		t.Errorf("2018 champion = %q (%d pts), want Palmeiras 80", a.Champion, a.ChampionPoints)
	}
	if !strings.Contains(b.Champion, "Flamengo") || b.ChampionPoints != 90 {
		t.Errorf("2019 champion = %q (%d pts), want Flamengo 90", b.Champion, b.ChampionPoints)
	}
	if a.Matches != 380 || b.Matches != 380 {
		t.Errorf("matches per season = %d/%d, want 380/380", a.Matches, b.Matches)
	}
}

// ---------------------------------------------------------------------------
// Players
// ---------------------------------------------------------------------------

func TestSearchPlayersNeymar(t *testing.T) {
	e := eng(t)
	res := e.SearchPlayers(PlayerSearchParams{Name: "Neymar"})
	if res.Total != 1 {
		t.Fatalf("Neymar search total = %d, want 1", res.Total)
	}
	p := res.Players[0]
	if p.Name != "Neymar Jr" || p.Overall != 92 || p.Position != "LW" ||
		p.Nationality != "Brazil" || p.Club != "Paris Saint-Germain" {
		t.Errorf("Neymar = %+v, want Overall 92 LW Brazil Paris Saint-Germain", p)
	}
}

func TestSearchPlayersBrazilians(t *testing.T) {
	e := eng(t)
	res := e.SearchPlayers(PlayerSearchParams{Nationality: "Brazil", SortBy: "overall", Order: "desc", Limit: 5})
	if res.Total != 827 {
		t.Errorf("Brazilian players = %d, want 827", res.Total)
	}
	if res.Shown != 5 || len(res.Players) != 5 {
		t.Errorf("shown = %d, want 5", res.Shown)
	}
	if len(res.Players) > 0 && res.Players[0].Name != "Neymar Jr" {
		t.Errorf("top Brazilian = %s, want Neymar Jr", res.Players[0].Name)
	}
	for i := 1; i < len(res.Players); i++ {
		if res.Players[i].Overall > res.Players[i-1].Overall {
			t.Error("results not sorted by overall desc")
		}
	}
}

func TestSearchPlayersByClubAndPosition(t *testing.T) {
	e := eng(t)
	res := e.SearchPlayers(PlayerSearchParams{Club: "Gremio"})
	if res.Total != 20 {
		t.Errorf("Grêmio players = %d, want 20", res.Total)
	}
	fwds := e.SearchPlayers(PlayerSearchParams{Nationality: "Brazil", Position: "Forward", MinOverall: 85, Limit: 200})
	if fwds.Total == 0 {
		t.Error("no high-rated Brazilian forwards found")
	}
	for _, p := range fwds.Players {
		if p.PositionGroup != "Forward" {
			t.Errorf("%s has position group %q, want Forward", p.Name, p.PositionGroup)
		}
	}
	gks := e.SearchPlayers(PlayerSearchParams{Position: "Goalkeeper", Limit: 3})
	if gks.Total == 0 {
		t.Error("no goalkeepers found")
	}
	for _, p := range gks.Players {
		if p.Position != "GK" {
			t.Errorf("%s position %q, want GK", p.Name, p.Position)
		}
	}
}

func TestPlayerDetails(t *testing.T) {
	e := eng(t)
	res, err := e.PlayerDetails("Neymar Jr", 0)
	if err != nil {
		t.Fatalf("PlayerDetails: %v", err)
	}
	if !res.Found || res.Player == nil || res.Player.Overall != 92 {
		t.Fatalf("Neymar details = %+v", res)
	}
	if len(res.Skills) == 0 {
		t.Error("no skill ratings returned")
	}
	// Accent-insensitive lookup.
	res2, err := e.PlayerDetails("neymar", 0)
	if err != nil || !res2.Found || res2.Player.Name != "Neymar Jr" {
		t.Errorf("accent/case-insensitive lookup failed: %+v %v", res2, err)
	}
}

func TestPlayerDetailsNotFoundIsHonest(t *testing.T) {
	e := eng(t)
	// Gabriel Barbosa (Gabigol) is genuinely absent from this FIFA extract;
	// the server must say so rather than invent a player.
	res, err := e.PlayerDetails("Gabriel Barbosa", 0)
	if err != nil {
		t.Fatalf("not-found should be a soft result: %v", err)
	}
	if res.Found || res.Player != nil {
		t.Errorf("expected not-found result, got %+v", res)
	}
	if !strings.Contains(res.Note, "No player") {
		t.Errorf("note = %q, want an explicit not-found message", res.Note)
	}
}

func TestPlayerDetailsByID(t *testing.T) {
	e := eng(t)
	st := e.Store()
	var neymarID int
	for i := range st.Players {
		if st.Players[i].Name == "Neymar Jr" {
			neymarID = i
			break
		}
	}
	res, err := e.PlayerDetails("", neymarID)
	if err != nil || !res.Found || res.Player.Name != "Neymar Jr" {
		t.Errorf("ID lookup failed: %+v %v", res, err)
	}
	if _, err := e.PlayerDetails("", 99999999); err == nil {
		t.Error("out-of-range ID should fail")
	}
}

// ---------------------------------------------------------------------------
// Club profile & discovery
// ---------------------------------------------------------------------------

func TestClubProfileFlamengoHonestGap(t *testing.T) {
	e := eng(t)
	res, err := e.ClubProfile("Flamengo")
	if err != nil {
		t.Fatalf("ClubProfile: %v", err)
	}
	if res.PlayerCount != 0 {
		t.Errorf("Flamengo FIFA players = %d, want 0 (club absent from the FIFA extract)", res.PlayerCount)
	}
	if res.Note == "" {
		t.Error("profile must explain the missing FIFA coverage")
	}
	if res.Record == nil || res.Record.Matches == 0 {
		t.Error("profile should still show the club's match record")
	}
}

func TestClubProfileGremio(t *testing.T) {
	e := eng(t)
	res, err := e.ClubProfile("Gremio")
	if err != nil {
		t.Fatalf("ClubProfile: %v", err)
	}
	if res.PlayerCount != 20 {
		t.Errorf("Grêmio players = %d, want 20", res.PlayerCount)
	}
	if res.AvgOverall < 70 || res.AvgOverall > 77 {
		t.Errorf("avg overall = %f, want ~73.4", res.AvgOverall)
	}
	if len(res.TopPlayers) == 0 || res.TopPlayers[0].Overall != 83 {
		t.Errorf("top player = %+v, want overall 83", res.TopPlayers)
	}
	if res.Record == nil || res.Record.Matches == 0 {
		t.Error("missing match record")
	}
}

func TestDatasetInfo(t *testing.T) {
	e := eng(t)
	info := e.DatasetInfo()
	if info.TotalMatches != 23954 {
		t.Errorf("total matches = %d, want 23954", info.TotalMatches)
	}
	if info.TotalPlayers != 18207 {
		t.Errorf("total players = %d, want 18207", info.TotalPlayers)
	}
	if len(info.Files) != 6 {
		t.Errorf("files = %d, want 6", len(info.Files))
	}
	if info.SeasonRange != "2003-2023" {
		t.Errorf("season range = %q, want 2003-2023", info.SeasonRange)
	}
	if len(info.Notes) == 0 {
		t.Error("dataset info should carry data-quality notes")
	}
}

func TestListCompetitions(t *testing.T) {
	e := eng(t)
	res := e.ListCompetitions()
	byID := map[string]CompetitionView{}
	for _, c := range res.Competitions {
		byID[c.ID] = c
	}
	if len(byID) != 5 {
		t.Errorf("%d competitions, want 5 (got %v)", len(byID), byID)
	}
	want := map[string]struct {
		n   int
		typ string
	}{
		"Brasileirao":         {14755, "league"},
		"Brasileirao Serie B": {3677, "league"},
		"Brasileirao Serie C": {1807, "league"},
		"Copa do Brasil":      {2460, "cup"},
		"Libertadores":        {1255, "cup"},
	}
	for id, w := range want {
		c, ok := byID[id]
		if !ok {
			t.Errorf("competition %q missing", id)
			continue
		}
		if c.Matches != w.n {
			t.Errorf("%s matches = %d, want %d", id, c.Matches, w.n)
		}
		if c.Type != w.typ {
			t.Errorf("%s type = %q, want %q", id, c.Type, w.typ)
		}
	}
}

func TestListTeams(t *testing.T) {
	e := eng(t)
	res := e.ListTeams("", 0, 1000)
	if res.Total == 0 {
		t.Fatal("no teams listed")
	}
	found := false
	for _, tv := range res.Teams {
		if tv.Base == "atletico mineiro" {
			found = true
			if tv.Matches <= 0 || tv.DisplayName == "" {
				t.Errorf("atletico mineiro entry malformed: %+v", tv)
			}
		}
	}
	if !found {
		t.Error("atletico mineiro not in team list")
	}
	// Limit honoured.
	limited := e.ListTeams("", 0, 5)
	if limited.Shown > 5 {
		t.Errorf("limit not applied: shown %d", limited.Shown)
	}
}

func TestResolveCompetitionAliases(t *testing.T) {
	e := eng(t)
	cases := map[string]string{
		"Brasileirao":           store.CompBrasileirao,
		"Brasileirão":           store.CompBrasileirao,
		"Serie A":               store.CompBrasileirao,
		"Série A":               store.CompBrasileirao,
		"Campeonato Brasileiro": store.CompBrasileirao,
		"Serie B":               store.CompSerieB,
		"Serie C":               store.CompSerieC,
		"Copa do Brasil":        store.CompCopaDoBrasil,
		"copa do brasil":        store.CompCopaDoBrasil,
		"Libertadores":          store.CompLibertadores,
		"Copa Libertadores":     store.CompLibertadores,
	}
	for in, want := range cases {
		got, ok := e.ResolveCompetition(in)
		if !ok || got != want {
			t.Errorf("ResolveCompetition(%q) = %q,%v want %q", in, got, ok, want)
		}
	}
	if _, ok := e.ResolveCompetition("Premier League"); ok {
		t.Error("unknown competition resolved")
	}
}
