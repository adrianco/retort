package store

import (
	"strings"
	"testing"
	"time"
)

// TestDataCoverage verifies the spec's "All 6 CSV files are loadable and
// queryable" criterion, with the row counts the spec documents.
func TestDataCoverage(t *testing.T) {
	st := mustStore(t)
	want := map[string]int{
		"Brasileirao_Matches.csv":        4180,
		"Brazilian_Cup_Matches.csv":      1337,
		"Libertadores_Matches.csv":       1255,
		"BR-Football-Dataset.csv":        10296,
		"novo_campeonato_brasileiro.csv": 6886,
	}
	seen := map[string]bool{}
	for _, fs := range st.FileStats {
		name := fs.Path
		if i := strings.LastIndexAny(name, "/\\"); i >= 0 {
			name = name[i+1:]
		}
		seen[name] = true
		if w, ok := want[name]; ok {
			if fs.Rows != w {
				t.Errorf("%s: loaded %d rows, spec says %d", name, fs.Rows, w)
			}
		}
	}
	for name := range want {
		if !seen[name] {
			t.Errorf("file %s was not loaded", name)
		}
	}
	if len(st.Players()) != 18207 {
		t.Errorf("loaded %d players, spec says 18207", len(st.Players()))
	}
	// Every match must carry a competition and both teams.
	for i, m := range st.Matches {
		if m.Competition == "" || m.HomeTeam == "" || m.AwayTeam == "" {
			t.Fatalf("match %d incomplete: %+v", i, m)
		}
	}
}

// TestDeduplication2019 verifies the core data-quality requirement: the three
// 2019 Brasileirão sources overlap heavily, and the merged store must contain
// exactly one 380-match season with 20 teams (not 576+ double-counted games).
func TestDeduplication2019(t *testing.T) {
	st := mustStore(t)
	matches, total, err := st.SearchMatches(MatchFilter{Competition: "Brasileirao", Season: 2019, Limit: 1000})
	if err != nil {
		t.Fatal(err)
	}
	if total != 380 {
		t.Errorf("2019 Brasileirão: got %d matches, want exactly 380", total)
	}
	teams := map[string]bool{}
	for _, m := range matches {
		teams[m.HomeTeam] = true
		teams[m.AwayTeam] = true
	}
	if len(teams) != 20 {
		t.Errorf("2019 Brasileirão: got %d distinct teams, want 20", len(teams))
	}
	// Each team plays 38 league matches (19 home + 19 away).
	for _, m := range matches {
		_ = m
	}
	homeCount := map[string]int{}
	for _, m := range matches {
		homeCount[m.HomeTeam]++
	}
	for team, n := range homeCount {
		if n != 19 {
			t.Errorf("team %s has %d home matches in 2019, want 19", team, n)
		}
	}
	if st.DuplicatesRemoved == 0 {
		t.Error("expected cross-file duplicates to be removed during load")
	}
}

// TestStandings2019 checks the spec's worked example: Flamengo champion with
// 90 points (28W, 6D, 4L, 86 GF, 37 GA), verified independently against the
// raw CSVs.
func TestStandings2019(t *testing.T) {
	st := mustStore(t)
	res, err := st.GetSeasonResult("Brasileirao", 2019)
	if err != nil {
		t.Fatal(err)
	}
	if res.Kind != "league" || res.Table == nil {
		t.Fatalf("expected a league table, got kind %q", res.Kind)
	}
	rows := res.Table.Rows
	if len(rows) != 20 {
		t.Fatalf("got %d standings rows, want 20", len(rows))
	}
	byTeam := map[string]StandingRow{}
	for _, r := range rows {
		byTeam[r.TeamCanonical] = r
	}
	want := []struct {
		canon                string
		pts, w, d, l, gf, ga int
	}{
		{"flamengo", 90, 28, 6, 4, 86, 37},
		{"santos", 74, 22, 8, 8, 60, 33},
		{"palmeiras", 74, 21, 11, 6, 61, 32},
		{"gremio", 65, 19, 8, 11, 64, 39},
		{"atletico-pr", 64, 18, 10, 10, 51, 32},
	}
	for _, c := range want {
		r, ok := byTeam[c.canon]
		if !ok {
			t.Errorf("team %s missing from standings", c.canon)
			continue
		}
		if r.Pts != c.pts || r.W != c.w || r.D != c.d || r.L != c.l || r.GF != c.gf || r.GA != c.ga {
			t.Errorf("%s: got %d pts (%dW %dD %dL, %d GF %d GA), want %d pts (%dW %dD %dL, %d GF %d GA)",
				c.canon, r.Pts, r.W, r.D, r.L, r.GF, r.GA, c.pts, c.w, c.d, c.l, c.gf, c.ga)
		}
	}
	// Champion and ordering.
	if rows[0].TeamCanonical != "flamengo" || rows[0].Pts != 90 {
		t.Errorf("champion should be Flamengo with 90 pts, got %s with %d", rows[0].Team, rows[0].Pts)
	}
	if res.Table.Champion != "flamengo" && !strings.Contains(res.Table.Champion, "Flamengo") {
		t.Errorf("Table.Champion = %q, want Flamengo", res.Table.Champion)
	}
	// Brazilian tie-breaker: wins before goal difference — Santos (22W) above
	// Palmeiras (21W) despite Palmeiras' better GD.
	if rows[1].TeamCanonical != "santos" || rows[2].TeamCanonical != "palmeiras" {
		t.Errorf("positions 2-3 should be Santos then Palmeiras (wins tie-break), got %s, %s",
			rows[1].Team, rows[2].Team)
	}
	// Points must be internally consistent for every row.
	for _, r := range rows {
		if r.Pts != 3*r.W+r.D {
			t.Errorf("%s: %d pts != 3*%dW+%dD", r.Team, r.Pts, r.W, r.D)
		}
		if r.W+r.D+r.L != 38 {
			t.Errorf("%s: %d+%d+%d != 38 matches", r.Team, r.W, r.D, r.L)
		}
	}
}

// TestUnplayedFixtures verifies NA/"-" goal values become Played=false
// fixtures rather than 0-0 results or parse errors. Most NA rows in the raw
// CSVs get real scores from other files (see TestScoreMergeCorinthians2022);
// these five never appear with a score anywhere.
func TestUnplayedFixtures(t *testing.T) {
	st := mustStore(t)
	unplayed := 0
	for _, m := range st.Matches {
		if !m.Played {
			unplayed++
			if m.HomeGoals != 0 || m.AwayGoals != 0 {
				t.Errorf("unplayed match %s vs %s has goals %d-%d", m.HomeTeam, m.AwayTeam, m.HomeGoals, m.AwayGoals)
			}
		}
	}
	if unplayed == 0 {
		t.Fatal("expected some unplayed fixtures (NA goals) in the data")
	}

	// Known example: the 2021-08-03 Copa do Brasil fixture Fluminense vs
	// Criciúma has NA goals in Brazilian_Cup_Matches.csv and no score in any
	// other file.
	found := false
	for _, m := range st.Matches {
		if m.Season == 2021 && m.Competition == CompCopaDoBrasil &&
			m.HomeTeam == "fluminense" && m.AwayTeam == "criciuma" && m.Round == "4" {
			found = true
			if m.Played {
				t.Errorf("Fluminense-Criciúma 2021 cup fixture should be unplayed, got %d-%d", m.HomeGoals, m.AwayGoals)
			}
		}
	}
	if !found {
		t.Error("expected the 2021 Fluminense vs Criciúma fixture to exist")
	}

	// Known example: the 2015 Libertadores round-of-16 Boca Juniors vs River
	// Plate row uses "-" for goals.
	for _, m := range st.Matches {
		if m.Season == 2015 && m.Competition == CompLibertadores &&
			m.HomeTeam == "boca juniors" && m.AwayTeam == "river plate" {
			if m.Played {
				t.Errorf("Boca-River 2015 (\"-\" goals) should be unplayed, got %d-%d", m.HomeGoals, m.AwayGoals)
			}
		}
	}
}

// TestScoreMergeCorinthians2022 verifies cross-file score merging: the
// Brasileirão CSV marks four Corinthians 2022 home fixtures NA, but the
// BR-Football dataset has their final scores; the merged record must use the
// real scores (19 played, 12W 4D 3L, 24 GF, 11 GA — verified against raw CSVs).
func TestScoreMergeCorinthians2022(t *testing.T) {
	st := mustStore(t)
	rec, err := st.TeamRecord("Corinthians", 2022, "Brasileirao")
	if err != nil {
		t.Fatal(err)
	}
	if rec.HomeMatches != 19 || rec.HomeWins != 12 || rec.HomeDraws != 4 || rec.HomeLosses != 3 ||
		rec.HomeGF != 24 || rec.HomeGA != 11 {
		t.Errorf("Corinthians 2022 home: got %d matches %dW %dD %dL %d GF %d GA, want 19 12 4 3 24 11",
			rec.HomeMatches, rec.HomeWins, rec.HomeDraws, rec.HomeLosses, rec.HomeGF, rec.HomeGA)
	}
	if rec.Unplayed != 0 {
		t.Errorf("expected all 19 home fixtures resolved by cross-file merge, got %d unplayed", rec.Unplayed)
	}

	// Same mechanism, league-file pair: the 2016-12-11 Chapecoense vs
	// Atlético-MG fixture is NA in Brasileirao_Matches.csv but 0-0 played in
	// novo_campeonato_brasileiro.csv — the real score must win.
	found := false
	for _, m := range st.Matches {
		if m.Season == 2016 && m.Competition == CompBrasileirao &&
			m.HomeTeam == "chapecoense" && m.AwayTeam == "atletico-mg" {
			found = true
			if !m.Played || m.HomeGoals != 0 || m.AwayGoals != 0 {
				t.Errorf("Chapecoense-Atletico-MG 2016 should merge to a played 0-0, got played=%v %d-%d (src %s)",
					m.Played, m.HomeGoals, m.AwayGoals, m.SourceFile)
			}
			if m.SourceFile != "novo_campeonato_brasileiro.csv" {
				t.Errorf("expected the scored novo row to win over the NA row, got source %s", m.SourceFile)
			}
		}
	}
	if !found {
		t.Error("expected the 2016 Chapecoense vs Atlético-MG fixture to exist")
	}
}

// TestLibertadores2019Final checks the spec-relevant Libertadores fact:
// Flamengo won the single-match 2019 final 2-1 over River Plate.
func TestLibertadores2019Final(t *testing.T) {
	st := mustStore(t)
	res, err := st.GetSeasonResult("Libertadores", 2019)
	if err != nil {
		t.Fatal(err)
	}
	if res.Kind != "knockout" || res.Cup == nil {
		t.Fatalf("expected knockout result, got kind %q", res.Kind)
	}
	cup := res.Cup
	if !strings.Contains(cup.Champion, "Flamengo") {
		t.Errorf("2019 Libertadores champion = %q, want Flamengo", cup.Champion)
	}
	if len(cup.Finals) != 1 {
		t.Fatalf("2019 final should be a single match, got %d", len(cup.Finals))
	}
	f := cup.Finals[0]
	if !(f.HomeTeam == "flamengo" && f.AwayTeam == "river plate" && f.HomeGoals == 2 && f.AwayGoals == 1) &&
		!(f.HomeTeam == "river plate" && f.AwayTeam == "flamengo" && f.AwayGoals == 2 && f.HomeGoals == 1) {
		t.Errorf("2019 final = %s %d-%d %s, want Flamengo 2-1 River Plate",
			st.DisplayTeam(f.HomeTeam), f.HomeGoals, f.AwayGoals, st.DisplayTeam(f.AwayTeam))
	}
	if !f.Date.Equal(time.Date(2019, 11, 23, 0, 0, 0, 0, time.UTC)) && f.Date.Format("2006-01-02") != "2019-11-23" {
		t.Errorf("2019 final date = %s, want 2019-11-23", f.Date.Format("2006-01-02"))
	}

	// The formatted bracket lists stages in tournament order (group stage
	// before knockouts) and the final as a full match line.
	out := st.FormatCupResult(cup)
	groupIdx := strings.Index(out, "group stage")
	finalIdx := strings.Index(out, "Final:")
	if groupIdx == -1 || finalIdx == -1 || groupIdx > finalIdx {
		t.Errorf("stages not in tournament order or final missing:\n%s", out)
	}
	if !strings.Contains(out, "Flamengo 2-1") {
		t.Errorf("final line should show the score:\n%s", out)
	}
}

// TestLibertadoresTwoLeggedFinals checks that two-legged finals (e.g. 2013)
// stay distinct after dedup: Olimpia beat Atlético-MG 2-0 and 2-0... actually
// Atlético-MG won the 2013 tie; either way both legs must be present.
func TestLibertadoresTwoLeggedFinals(t *testing.T) {
	st := mustStore(t)
	res, err := st.GetSeasonResult("Libertadores", 2013)
	if err != nil {
		t.Fatal(err)
	}
	cup := res.Cup
	if cup == nil {
		t.Fatal("expected cup result for 2013")
	}
	if len(cup.Finals) != 2 {
		t.Errorf("2013 final should have 2 legs, got %d", len(cup.Finals))
	}
	for _, f := range cup.Finals {
		teams := map[string]bool{f.HomeTeam: true, f.AwayTeam: true}
		if !teams["olimpia-par"] || !teams["atletico-mg"] {
			t.Errorf("2013 final leg involves %s vs %s, want Olimpia vs Atlético-MG",
				st.DisplayTeam(f.HomeTeam), st.DisplayTeam(f.AwayTeam))
		}
	}
}

// TestHeadToHead checks the spec's example question "Show me all Flamengo vs
// Fluminense matches" and its answer shape.
func TestHeadToHead(t *testing.T) {
	st := mustStore(t)
	h, err := st.HeadToHead("Flamengo", "Fluminense", "", 100)
	if err != nil {
		t.Fatal(err)
	}
	if h.TotalMeetings == 0 {
		t.Fatal("expected Flamengo-Fluminense meetings in the data")
	}
	if h.WinsA+h.WinsB+h.Draws != h.TotalMeetings {
		t.Errorf("wins(%d)+wins(%d)+draws(%d) != meetings(%d)", h.WinsA, h.WinsB, h.Draws, h.TotalMeetings)
	}
	if h.TeamACanon != "flamengo" || h.TeamBCanon != "fluminense" {
		t.Errorf("canon keys = %q/%q", h.TeamACanon, h.TeamBCanon)
	}
	// Most recent meeting first.
	if len(h.Matches) > 1 {
		if h.Matches[0].Date.Before(h.Matches[1].Date) {
			t.Error("matches should be sorted newest first")
		}
	}
	if h.LastMeeting == "" {
		t.Error("expected a last-meeting date")
	}
	// Derby annotation for the header.
	if ann := st.DerbyAnnotation("flamengo", "fluminense"); ann == "" {
		t.Error("Flamengo-Fluminense should be annotated as a derby")
	}
	if ann := st.DerbyAnnotation("flamengo", "santos"); ann != "" {
		t.Errorf("Flamengo-Santos should not be a derby, got %q", ann)
	}
}

// TestSearchMatchesFilters exercises the spec's match-query criteria: team,
// date range, competition, season, home/away, finals-only.
func TestSearchMatchesFilters(t *testing.T) {
	st := mustStore(t)

	// Team filter (either side).
	ms, total, err := st.SearchMatches(MatchFilter{Team: "Palmeiras", Season: 2023, Limit: 500})
	if err != nil {
		t.Fatal(err)
	}
	if total < 30 {
		t.Errorf("Palmeiras 2023: got %d matches, expected a full season plus cups", total)
	}
	for _, m := range ms {
		if m.HomeTeam != "palmeiras" && m.AwayTeam != "palmeiras" {
			t.Errorf("team filter leaked %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}

	// Home/away filter.
	ms, _, err = st.SearchMatches(MatchFilter{HomeTeam: "Flamengo", Season: 2019, Limit: 100})
	if err != nil {
		t.Fatal(err)
	}
	for _, m := range ms {
		if m.HomeTeam != "flamengo" {
			t.Errorf("home_team filter leaked away fixture %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}

	// Date range: November 2019 must contain the Libertadores final.
	from := time.Date(2019, 11, 1, 0, 0, 0, 0, time.UTC)
	to := time.Date(2019, 11, 30, 23, 59, 59, 0, time.UTC)
	ms, _, err = st.SearchMatches(MatchFilter{Team: "Flamengo", DateFrom: from, DateTo: to, Limit: 100})
	if err != nil {
		t.Fatal(err)
	}
	foundFinal := false
	for _, m := range ms {
		if m.Competition == CompLibertadores && m.Stage == "final" {
			foundFinal = true
		}
	}
	if !foundFinal {
		t.Error("expected the 2019-11-23 Libertadores final in the November 2019 window")
	}

	// Finals only: Copa do Brasil.
	ms, total, err = st.SearchMatches(MatchFilter{Competition: "Copa do Brasil", FinalOnly: true, Limit: 100})
	if err != nil {
		t.Fatal(err)
	}
	if total == 0 {
		t.Error("expected Copa do Brasil finals in the data")
	}
	for _, m := range ms {
		if !st.IsFinal(m) {
			t.Errorf("final_only leaked non-final %s vs %s round %s", m.HomeTeam, m.AwayTeam, m.Round)
		}
	}

	// Unknown competition is an error, not empty results.
	if _, _, err := st.SearchMatches(MatchFilter{Competition: "Premier League"}); err == nil {
		t.Error("expected error for unknown competition")
	}
}

// TestTeamRecord checks the spec's team-query example shape and the
// "performance by competition" requirement.
func TestTeamRecord(t *testing.T) {
	st := mustStore(t)
	rec, err := st.TeamRecord("Palmeiras", 2023, "")
	if err != nil {
		t.Fatal(err)
	}
	if rec.Matches == 0 {
		t.Fatal("expected Palmeiras 2023 record")
	}
	if rec.Wins+rec.Draws+rec.Losses != rec.Matches {
		t.Errorf("W+D+L (%d+%d+%d) != matches (%d)", rec.Wins, rec.Draws, rec.Losses, rec.Matches)
	}
	if rec.GoalsFor != rec.HomeGF+rec.AwayGF || rec.GoalsAgainst != rec.HomeGA+rec.AwayGA {
		t.Error("GF/GA split does not add up")
	}
	if rec.HomeMatches+rec.AwayMatches != rec.Matches {
		t.Error("home+away != total matches")
	}

	// Competition-filtered record.
	recLib, err := st.TeamRecord("Palmeiras", 0, "Libertadores")
	if err != nil {
		t.Fatal(err)
	}
	if recLib.Matches == 0 {
		t.Error("expected Palmeiras Libertadores history")
	}
	for _, i := range st.TeamMatches("palmeiras") {
		if st.Matches[i].Competition == CompLibertadores {
			goto ok
		}
	}
	t.Error("Palmeiras should have Libertadores matches indexed")
ok:
}

// TestPlayerQueries covers the spec's player-query requirements: name search,
// nationality filter, club filter (including graceful handling of clubs the
// FIFA 19 dataset does not cover, e.g. Flamengo).
func TestPlayerQueries(t *testing.T) {
	st := mustStore(t)

	// Name search: Neymar.
	players, total, err := st.SearchPlayers(PlayerFilter{Name: "Neymar", Limit: 10})
	if err != nil {
		t.Fatal(err)
	}
	if total == 0 {
		t.Fatal("expected to find Neymar")
	}
	if players[0].Overall != 92 || players[0].Position != "LW" {
		t.Errorf("Neymar = overall %d position %s, want 92 LW", players[0].Overall, players[0].Position)
	}
	if !strings.Contains(players[0].Club, "Paris") {
		t.Errorf("Neymar club = %q, want Paris Saint-Germain", players[0].Club)
	}

	// Nationality filter: Brazilian players.
	_, totalBR, err := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 1})
	if err != nil {
		t.Fatal(err)
	}
	if totalBR != 827 {
		t.Errorf("Brazilian players = %d, want 827", totalBR)
	}
	// "brazilian" maps to Brazil too.
	_, totalBR2, err := st.SearchPlayers(PlayerFilter{Nationality: "brazilian", Limit: 1})
	if err != nil {
		t.Fatal(err)
	}
	if totalBR2 != totalBR {
		t.Errorf("\"brazilian\" gave %d, \"Brazil\" gave %d", totalBR2, totalBR)
	}

	// Club filter with a club present in the data.
	_, totalAtleticoMG, err := st.SearchPlayers(PlayerFilter{Club: "Atlético Mineiro", Limit: 1})
	if err != nil {
		t.Fatal(err)
	}
	if totalAtleticoMG != 20 {
		t.Errorf("Atlético Mineiro players = %d, want 20", totalAtleticoMG)
	}

	// Club filter with an unlicensed club: graceful empty result, no error.
	players, totalFla, err := st.SearchPlayers(PlayerFilter{Club: "Flamengo", Limit: 10})
	if err != nil {
		t.Fatal(err)
	}
	if totalFla != 0 || len(players) != 0 {
		t.Errorf("Flamengo is not in the FIFA 19 data; got %d players", totalFla)
	}
	clubs := st.BrazilianClubsInFIFA()
	if len(clubs) == 0 {
		t.Error("expected Brazilian clubs present in the FIFA data for suggestions")
	}

	// Position role group.
	_, totalFwd, err := st.SearchPlayers(PlayerFilter{Position: "forward", Nationality: "Brazil", Limit: 1})
	if err != nil {
		t.Fatal(err)
	}
	if totalFwd == 0 {
		t.Error("expected Brazilian forwards in the data")
	}

	// Cross-file link: players at a club that also has match data.
	atClub := st.PlayersAtClub("atletico-mg")
	if len(atClub) != 20 {
		t.Errorf("PlayersAtClub(atletico-mg) = %d, want 20", len(atClub))
	}
}

// TestKnowledgeGraph covers the spec's "knowledge graph interface" goal and
// the cross-file (player + match data) requirement.
func TestKnowledgeGraph(t *testing.T) {
	st := mustStore(t)
	g := st.Graph()
	if g == nil {
		t.Fatal("graph is nil")
	}
	if g.NodeCount() == 0 || g.EdgeCount() == 0 {
		t.Fatalf("graph too small: %d nodes, %d edges", g.NodeCount(), g.EdgeCount())
	}

	// Team node resolves and connects to competitions.
	node, err := st.ResolveEntity("Palmeiras")
	if err != nil {
		t.Fatal(err)
	}
	if node.Type != NodeTeam {
		t.Errorf("Palmeiras resolved to %q node, want team", node.Type)
	}
	edges, _ := g.Neighbors(node.ID)
	comps := map[string]int{}
	for _, e := range edges {
		if e.Relation == RelPlaysIn {
			if n, ok := g.Node(e.To); ok {
				comps[n.Label] = e.Weight
			}
		}
	}
	if comps[CompBrasileirao] == 0 {
		t.Error("Palmeiras should have a PLAYS_IN edge to Brasileirão")
	}
	if comps[CompLibertadores] == 0 {
		t.Error("Palmeiras should have a PLAYS_IN edge to Copa Libertadores")
	}

	// Player node resolves and connects to a club.
	pnode, err := st.ResolveEntity("Neymar")
	if err != nil {
		t.Fatal(err)
	}
	if pnode.Type != NodePlayer {
		t.Errorf("Neymar resolved to %q node, want player", pnode.Type)
	}
	pedges, _ := g.Neighbors(pnode.ID)
	foundClub := false
	for _, e := range pedges {
		if e.Relation == RelPlaysFor {
			foundClub = true
		}
	}
	if !foundClub {
		t.Error("Neymar should have a PLAYS_FOR edge to his club")
	}

	// Top opponents works for a big club.
	opps := st.TopOpponents("palmeiras", 5)
	if len(opps) == 0 || opps[0].Matches == 0 {
		t.Error("expected top opponents for Palmeiras")
	}
}

// TestLeagueSummary covers the spec's statistical-analysis requirements.
func TestLeagueSummary(t *testing.T) {
	st := mustStore(t)
	sum, err := st.LeagueSummary("Brasileirao", 2019, "")
	if err != nil {
		t.Fatal(err)
	}
	if sum.Matches != 380 {
		t.Errorf("2019 Brasileirão summary: %d matches, want 380", sum.Matches)
	}
	if sum.TotalGoals != 876 {
		t.Errorf("2019 total goals = %d, want 876 (86+... verified independently)", sum.TotalGoals)
	}
	if sum.AvgGoals <= 2 || sum.AvgGoals >= 3 {
		t.Errorf("average goals per match = %.2f, expected ~2.3", sum.AvgGoals)
	}
	if len(sum.TopAttacks) == 0 || sum.TopAttacks[0].Team != "Flamengo" || sum.TopAttacks[0].Goals != 86 {
		t.Errorf("top attack = %+v, want Flamengo 86", sum.TopAttacks)
	}
	if sum.BestHome == nil || sum.BestAway == nil {
		t.Error("expected best home/away records")
	}
	if len(sum.BiggestWins) == 0 {
		t.Error("expected biggest wins")
	}

	// Team trend.
	sum2, err := st.LeagueSummary("", 0, "Flamengo")
	if err != nil {
		t.Fatal(err)
	}
	if len(sum2.TeamTrend) == 0 {
		t.Error("expected a season-by-season trend for Flamengo")
	}
}

// TestPerformance encodes the spec's query-performance criteria: simple
// lookups < 2s, aggregate queries < 5s. In-memory queries should be far
// faster; the bounds are generous on purpose.
func TestPerformance(t *testing.T) {
	st := mustStore(t)

	start := time.Now()
	if _, _, err := st.SearchMatches(MatchFilter{Team: "Corinthians", Limit: 500}); err != nil {
		t.Fatal(err)
	}
	if d := time.Since(start); d > 2*time.Second {
		t.Errorf("simple lookup took %v, spec requires < 2s", d)
	}

	start = time.Now()
	if _, err := st.LeagueSummary("", 0, ""); err != nil {
		t.Fatal(err)
	}
	if d := time.Since(start); d > 5*time.Second {
		t.Errorf("aggregate query took %v, spec requires < 5s", d)
	}
}

// TestCupFinalDetection verifies the final-round heuristic:
//   - 2020 final = round 8 (Palmeiras beat Grêmio; legs played Feb/Mar 2021)
//   - 2021 coverage stops at round 4 → no final is marked for that season
//   - 2012 final = round 6 and 2016 final = round 7 (formats differed)
//   - the year-boundary duplicates (BR-Football dates the March 2021 legs as
//     season 2021) dedupe into the cup file's season-2020 rows.
func TestCupFinalDetection(t *testing.T) {
	st := mustStore(t)

	finals := func(season int) []Match {
		var out []Match
		for _, m := range st.Matches {
			if m.Competition == CompCopaDoBrasil && m.Season == season && st.IsFinal(m) {
				out = append(out, m)
			}
		}
		return out
	}

	for _, c := range []struct {
		season int
		round  string
	}{
		{2012, "6"},
		{2013, "8"},
		{2016, "7"},
		{2019, "8"},
		{2020, "8"},
	} {
		got := finals(c.season)
		if len(got) != 2 {
			t.Errorf("%d Copa do Brasil: got %d finals, want 2 legs", c.season, len(got))
			continue
		}
		for _, m := range got {
			if m.Round != c.round {
				t.Errorf("%d final should be round %s, got %q", c.season, c.round, m.Round)
			}
		}
	}

	// 2021: coverage stops at round 4 → nothing may be labelled a final.
	for _, m := range finals(2021) {
		t.Errorf("2021 round %s must not be a final (incomplete coverage)", m.Round)
	}

	// Year-boundary dedup: the March 2021 final legs exist exactly once
	// (the cup file's season-2020 rows win over BR-Football's season-2021
	// copies, which carry no round information).
	count := 0
	for _, m := range st.Matches {
		if m.Competition != CompCopaDoBrasil || !m.HasDate || m.Date.Year() != 2021 {
			continue
		}
		pair := (m.HomeTeam == "palmeiras" && m.AwayTeam == "gremio") ||
			(m.HomeTeam == "gremio" && m.AwayTeam == "palmeiras")
		if pair {
			count++
		}
	}
	if count != 2 {
		t.Errorf("expected exactly 2 Palmeiras-Grêmio 2021-dated final legs after dedup, got %d", count)
	}
}

// TestCompetitionsCoverage checks list_competitions data.
func TestCompetitionsCoverage(t *testing.T) {
	st := mustStore(t)
	infos := st.ListCompetitions()
	byName := map[string]CompInfo{}
	for _, i := range infos {
		byName[i.Name] = i
	}
	bra, ok := byName[CompBrasileirao]
	if !ok {
		t.Fatalf("Brasileirão missing from %v", byName)
	}
	if bra.MinSeason != 2003 || bra.MaxSeason != 2023 {
		t.Errorf("Brasileirão seasons = %d-%d, want 2003-2023 (novo + brasileirao + BR-Football merge)",
			bra.MinSeason, bra.MaxSeason)
	}
	if len(byName[CompLibertadores].Sources) == 0 {
		t.Error("Libertadores should list source files")
	}
}
