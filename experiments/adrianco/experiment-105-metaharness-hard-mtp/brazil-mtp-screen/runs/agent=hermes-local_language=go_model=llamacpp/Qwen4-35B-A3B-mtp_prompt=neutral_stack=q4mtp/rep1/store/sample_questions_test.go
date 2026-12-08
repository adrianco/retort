package store

import (
	"sort"
	"strings"
	"testing"
	"time"
)

// This file answers every sample question from the specification
// (TASK.md "Sample Questions and Expected Behaviors" plus the per-category
// "Example questions"), asserting against oracles computed from the CSVs.
// The success criteria require at least 20 answerable questions, cross-file
// queries, and sub-2s/sub-5s response times — all exercised here.

func TestSampleQuestions_SimpleLookups(t *testing.T) {
	st := mustStore(t)

	// Q: "When did Flamengo last play Corinthians?" / "What was the score?"
	// Across all datasets the most recent meeting is in 2023 (BR-Football);
	// within the 2012-2022 Brasileirão file it is 2022-11-02 (score unplayed).
	h2h, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Corinthians"})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	if h2h.Total == 0 || len(h2h.Recent) == 0 {
		t.Fatalf("no Flamengo-Corinthians meetings found")
	}
	last := h2h.Recent[0]
	if last.Date < "2023-01-01" || last.Dataset != DatasetBRFootball {
		t.Errorf("most recent Fla x Cor = %s (%s), want a 2023 br_football match", last.Date, last.Dataset)
	}

	// Same query restricted to the Brasileirão dataset: newest fixture has
	// no recorded score (one of the 82 NA rows), and the newest *played*
	// meeting is 2022-07-10 Corinthians 1-0 Flamengo.
	h2hFile, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Corinthians", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("HeadToHead file1: %v", err)
	}
	if len(h2hFile.Recent) == 0 || h2hFile.Recent[0].Date != "2022-11-02" {
		t.Errorf("file1 newest Fla x Cor = %v, want 2022-11-02", h2hFile.Recent[0].Date)
	}
	if h2hFile.Recent[0].HomeGoals != nil || h2hFile.Recent[0].AwayGoals != nil {
		t.Errorf("2022-11-02 should have no score recorded")
	}
	if h2hFile.NoScore < 1 {
		t.Errorf("matches_without_score = %d, want >= 1", h2hFile.NoScore)
	}
	// "What was the score?" for the newest played meeting.
	played, _ := st.SearchMatches(MatchFilter{
		Team: "Flamengo", Opponent: "Corinthians", Dataset: DatasetBrasileirao, Limit: 50,
	})
	var lastPlayed *Match
	for i := range played {
		if played[i].HomeGoals != nil && played[i].AwayGoals != nil {
			lastPlayed = &played[i]
			break // newest first
		}
	}
	if lastPlayed == nil || lastPlayed.Date != "2022-07-10" ||
		*lastPlayed.HomeGoals != 1 || *lastPlayed.AwayGoals != 0 || lastPlayed.Home.Base != "corinthians" {
		t.Errorf("newest played Fla x Cor = %+v, want 2022-07-10 Corinthians 1-0 Flamengo", lastPlayed)
	}

	// Q: "Who is Gabriel Barbosa?" — not in the FIFA snapshot; the answer
	// must be an empty result set, never invented players.
	players, total := st.SearchPlayers(PlayerFilter{Name: "Gabriel Barbosa"})
	if total != 0 || len(players) != 0 {
		t.Errorf("Gabriel Barbosa: %d players, want 0 (name absent from FIFA data)", total)
	}
}

func TestSampleQuestions_MatchQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "Show me all Flamengo vs Fluminense matches" (Brasileirão file).
	h2h, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Fluminense", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	if h2h.Total != 22 || h2h.WinsA != 9 || h2h.WinsB != 9 || h2h.Draws != 4 {
		t.Errorf("Fla-Flu = %d (%d/%d/%d), want 22 (9/9/4)", h2h.Total, h2h.WinsA, h2h.WinsB, h2h.Draws)
	}
	for _, m := range h2h.Recent {
		if m.Date == "" || m.Competition == "" {
			t.Errorf("match missing required fields: %+v", m)
		}
	}

	// Q: "What matches did Palmeiras play in 2023?" — only the extended
	// dataset covers 2023; every hit must come from it.
	matches, total := st.SearchMatches(MatchFilter{Team: "Palmeiras", Season: 2023, Limit: 100})
	if total != 43 {
		t.Errorf("Palmeiras 2023 = %d, want 43", total)
	}
	for _, m := range matches {
		if m.Dataset != DatasetBRFootball {
			t.Errorf("unexpected dataset for 2023: %s", m.Dataset)
		}
	}

	// Q: "Find all Copa do Brasil finals" — round 8 is the final (two legs
	// per season); oracle: 14 finals matches.
	finals, total := st.SearchMatches(MatchFilter{Competition: "Copa do Brasil", Round: "8", Dataset: DatasetCopaDoBrasil})
	if total != 14 || len(finals) != 14 {
		t.Errorf("Copa finals = %d/%d, want 14/14", len(finals), total)
	}
	for _, m := range finals {
		if m.Round != "8" {
			t.Errorf("non-final in results: %s round %s", m.HomeTeam, m.Round)
		}
	}
}

func TestSampleQuestions_TeamQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "What is Corinthians' home record in 2022?"
	// Oracle: 19 home fixtures, 4 without scores -> 15 played: 10W 4D 1L,
	// 21 scored, 7 conceded.
	res, err := st.TeamStats(TeamStatsQuery{Team: "Corinthians", Season: 2022, Venue: "home", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	r := res.Record
	if r.Matches != 15 || r.Wins != 10 || r.Draws != 4 || r.Losses != 1 || r.GoalsFor != 21 || r.GoalsAgainst != 7 {
		t.Errorf("Corinthians home 2022 = %+v, want 15 played 10/4/1 21/7", r)
	}
	if res.SkippedNoScore != 4 {
		t.Errorf("skipped_no_score = %d, want 4", res.SkippedNoScore)
	}

	// Q: "Which team scored the most goals in Serie A 2023?"
	// "Serie A" alone resolves to the 2012-2022 file; the error must point
	// the agent at br_football, which then answers: Gremio, 63 goals.
	if _, _, err := st.Standings("Serie A", 2023, ""); err == nil ||
		!strings.Contains(err.Error(), DatasetBRFootball) {
		t.Errorf("expected recoverable coverage error, got %v", err)
	}
	rows, _, err := st.Standings("Brasileirão Serie A", 2023, DatasetBRFootball)
	if err != nil {
		t.Fatalf("Standings 2023: %v", err)
	}
	if len(rows) != 20 {
		t.Fatalf("2023 table has %d rows, want 20 (Atlético-MG and Atlético-PR must stay distinct)", len(rows))
	}
	best := rows[0]
	for _, row := range rows[1:] {
		if row.GoalsFor > best.GoalsFor {
			best = row
		}
	}
	if best.Key != "gremio" || best.GoalsFor != 63 {
		t.Errorf("top scorers = %s %d, want gremio 63", best.Team, best.GoalsFor)
	}

	// Q: "Compare Palmeiras and Santos head-to-head" (Brasileirão file).
	h2h, err := st.HeadToHead(H2HQuery{TeamA: "Palmeiras", TeamB: "Santos", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	if h2h.Total != 20 || h2h.WinsA != 8 || h2h.WinsB != 9 || h2h.Draws != 3 {
		t.Errorf("Pal x Santos = %d (%d/%d/%d), want 20 (8/9/3)", h2h.Total, h2h.WinsA, h2h.WinsB, h2h.Draws)
	}
}

func TestSampleQuestions_PlayerQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "Find all Brazilian players in the dataset" — oracle: 827.
	_, total := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 1})
	if total != 827 {
		t.Errorf("Brazilians = %d, want 827", total)
	}

	// Q: "Who are the highest-rated players at Flamengo?" — Flamengo is
	// absent from the FIFA snapshot; the answer must be empty plus an
	// explanatory note (cross-file honesty, never fabricated players).
	sum, err := st.ClubPlayersSummary("Flamengo")
	if err != nil {
		t.Fatalf("ClubPlayersSummary: %v", err)
	}
	if sum["total_players"].(int) != 0 {
		t.Errorf("Flamengo players = %v, want 0", sum["total_players"])
	}
	if note, _ := sum["note"].(string); note == "" {
		t.Errorf("expected explanatory note for absent club")
	}

	// Q: "Show me all forwards from São Paulo FC" — São Paulo is also
	// absent from FIFA 19; again empty + note, and the match-data side of
	// the club is still rich (cross-file queries work).
	sp, err := st.ClubPlayersSummary("Sao Paulo")
	if err != nil {
		t.Fatalf("ClubPlayersSummary: %v", err)
	}
	if sp["total_players"].(int) != 0 {
		t.Errorf("Sao Paulo players = %v, want 0", sp["total_players"])
	}
	overview, err := st.TeamOverview("São Paulo", 0)
	if err != nil {
		t.Fatalf("TeamOverview: %v", err)
	}
	rec, ok := overview["record_all_competitions"].(Record)
	if !ok || rec.Matches < 300 {
		t.Errorf("São Paulo match record = %v, want >= 300 matches across datasets", overview["record_all_competitions"])
	}
}

func TestSampleQuestions_CompetitionQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "Who won the 2019 Brasileirão?" — Flamengo, 90 pts.
	rows, _, err := st.Standings("Brasileirão Serie A", 2019, "")
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if rows[0].Key != "flamengo" || rows[0].Points != 90 {
		t.Errorf("2019 champion = %s %d pts, want flamengo 90", rows[0].Team, rows[0].Points)
	}

	// Q: "Show the 2018 Copa Libertadores bracket" — knockout stages of
	// 2018 per the data: round of 16 (16), quarterfinals (8), semifinals (4),
	// final two legs (2) = 30 matches.
	knockoutTotal := 0
	for _, stage := range []string{"round of 16", "quarterfinals", "semifinals", "final"} {
		_, n := st.SearchMatches(MatchFilter{
			Competition: "Libertadores", Season: 2018, Stage: stage, Dataset: DatasetLibertadores, Limit: 50,
		})
		knockoutTotal += n
	}
	if knockoutTotal != 30 {
		t.Errorf("2018 Libertadores knockout matches = %d, want 30", knockoutTotal)
	}
	final, _ := st.SearchMatches(MatchFilter{
		Competition: "Libertadores", Season: 2018, Stage: "final", Dataset: DatasetLibertadores, Limit: 10,
	})
	if len(final) != 2 {
		t.Fatalf("2018 final legs = %d, want 2", len(final))
	}
	// Oracle: leg 1 2018-11-11 Boca Juniors 2-2 River Plate;
	// leg 2 2018-12-09 River Plate 3-1 Boca Juniors.
	byDate := map[string]Match{}
	for _, m := range final {
		byDate[m.Date] = m
	}
	leg1, ok := byDate["2018-11-11"]
	if !ok || *leg1.HomeGoals != 2 || *leg1.AwayGoals != 2 || leg1.Home.Base != "boca juniors" {
		t.Errorf("2018 final leg 1 = %+v, want Boca Juniors 2-2 River Plate", leg1)
	}
	leg2, ok := byDate["2018-12-09"]
	if !ok || *leg2.HomeGoals != 3 || *leg2.AwayGoals != 1 || leg2.Home.Base != "river plate" {
		t.Errorf("2018 final leg 2 = %+v, want River Plate 3-1 Boca Juniors", leg2)
	}

	// Q: "Which teams were relegated in 2020?" — inferable as clubs in the
	// 2019 table that are absent from the 2020 table (Brasileirão file).
	// Oracle: Avaí, Chapecoense, Cruzeiro and Ceará(Csa) went down.
	in2019 := map[string]bool{}
	for _, tm := range st.ListTeams("", DatasetBrasileirao, 2019) {
		in2019[tm.Key+"/"+tm.Qualifier] = true
	}
	in2020 := map[string]bool{}
	for _, tm := range st.ListTeams("", DatasetBrasileirao, 2020) {
		in2020[tm.Key+"/"+tm.Qualifier] = true
	}
	relegated := []string{}
	for k := range in2019 {
		if !in2020[k] {
			relegated = append(relegated, k)
		}
	}
	sort.Strings(relegated)
	want := []string{"chapecoense/SC", "cruzeiro/MG", "csa/AL", "avai/SC"}
	sort.Strings(want)
	if strings.Join(relegated, ",") != strings.Join(want, ",") {
		t.Errorf("relegated after 2019 = %v, want %v", relegated, want)
	}
}

func TestSampleQuestions_StatisticalAnalysis(t *testing.T) {
	st := mustStore(t)

	// Q: "What's the average goals per match in the Brasileirão?"
	stats, err := st.AggregateStats("", DatasetBrasileirao, 0)
	if err != nil {
		t.Fatalf("AggregateStats: %v", err)
	}
	if stats.AverageGoalsPerMatch != 2.36 {
		t.Errorf("avg goals = %v, want 2.36", stats.AverageGoalsPerMatch)
	}
	if stats.HomeWinRatePct != 48.7 || stats.DrawRatePct != 27.1 || stats.AwayWinRatePct != 24.2 {
		t.Errorf("rates = %v/%v/%v, want 48.7/27.1/24.2", stats.HomeWinRatePct, stats.DrawRatePct, stats.AwayWinRatePct)
	}

	// Q: "Which team has the best away record?" — Palmeiras, 37.1%.
	if len(stats.BestAwayTeams) == 0 {
		t.Fatalf("no away records computed")
	}
	bestAway := stats.BestAwayTeams[0]
	if bestAway.Key != "palmeiras" || bestAway.WinRatePct != 37.1 {
		t.Errorf("best away = %s %v%%, want palmeiras 37.1%%", bestAway.Key, bestAway.WinRatePct)
	}
	// Q: "Which team has the best home record?" — Atlético-MG, 63.9%.
	if len(stats.BestHomeTeams) == 0 || stats.BestHomeTeams[0].Key != "atletico" ||
		stats.BestHomeTeams[0].WinRatePct != 63.9 {
		t.Errorf("best home = %+v, want atletico/MG 63.9%%", stats.BestHomeTeams)
	}

	// Q: "Show me the biggest wins in the dataset" — overall top victory:
	// São Paulo 9-1 4 de Julho (Copa do Brasil, 2021-06-08).
	wins := st.BiggestWins("", "", 0, 3)
	if len(wins) == 0 {
		t.Fatalf("no biggest wins")
	}
	top := wins[0]
	if top.Home.Base != "sao paulo" || *top.HomeGoals != 9 || top.Away.Base != "4 julho" || *top.AwayGoals != 1 {
		t.Errorf("biggest win = %s %d-%d %s, want São Paulo 9-1 4 de Julho",
			top.HomeTeam, *top.HomeGoals, *top.AwayGoals, top.AwayTeam)
	}
}

func TestSampleQuestions_RelationshipQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "Which players play for Flamengo?" — FIFA snapshot has none.
	players, total := st.SearchPlayers(PlayerFilter{Club: "Flamengo", Limit: 50})
	if total != 0 || len(players) != 0 {
		t.Errorf("Flamengo players = %d, want 0", total)
	}
	// A Brazilian club that IS in the snapshot answers properly.
	santos, total := st.SearchPlayers(PlayerFilter{Club: "Santos", PositionGroup: "forward", Limit: 50})
	if total == 0 {
		t.Errorf("no Santos forwards found")
	}
	for _, p := range santos {
		if !positionInGroup(p.Position, "forward") {
			t.Errorf("%s (%s) not a forward", p.Name, p.Position)
		}
	}

	// Q: "Show me all derbies in 2023" — the Fla-Flu derby in 2023 exists
	// only in the extended dataset: oracle 4 meetings.
	derby, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Fluminense", Season: 2023})
	if err != nil {
		t.Fatalf("HeadToHead 2023: %v", err)
	}
	if derby.Total != 4 {
		t.Errorf("2023 Fla-Flu = %d, want 4", derby.Total)
	}

	// Q: "What competitions has Palmeiras played in?" — cross-file view.
	overview, err := st.TeamOverview("Palmeiras", 0)
	if err != nil {
		t.Fatalf("TeamOverview: %v", err)
	}
	comps, ok := overview["record_by_competition"].(map[string]Record)
	if !ok || len(comps) < 2 {
		t.Fatalf("expected >= 2 competitions, got %v", overview["record_by_competition"])
	}
	if _, ok := comps[CompBrasileirao]; !ok {
		t.Errorf("expected Brasileirão Serie A in %v", comps)
	}
	if _, ok := comps[CompCopaDoBrasil]; !ok {
		t.Errorf("expected Copa do Brasil in %v", comps)
	}
	// Cross-file: the FIFA section exists even when empty.
	if _, ok := overview["fifa_players"].(map[string]any); !ok {
		t.Errorf("expected fifa_players section")
	}
}

func TestSampleQuestions_AnalyticalQueries(t *testing.T) {
	st := mustStore(t)

	// Q: "Who are the top Brazilian players?"
	players, _ := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Sort: "overall", Limit: 5})
	if len(players) != 5 || players[0].Name != "Neymar Jr" || players[0].Overall != 92 {
		t.Errorf("top Brazilians = %v, want Neymar Jr 92 first", playerNames(players))
	}

	// Q: "Compare the 2018 and 2019 seasons"
	s18, err := st.SeasonSummary("Brasileirão Serie A", 2018, "")
	if err != nil {
		t.Fatalf("SeasonSummary 2018: %v", err)
	}
	s19, err := st.SeasonSummary("Brasileirão Serie A", 2019, "")
	if err != nil {
		t.Fatalf("SeasonSummary 2019: %v", err)
	}
	if s18.Champion == nil || s18.Champion.Key != "palmeiras" || s18.Champion.Points != 80 {
		t.Errorf("2018 champion = %+v, want palmeiras 80", s18.Champion)
	}
	if s19.Champion == nil || s19.Champion.Key != "flamengo" || s19.Champion.Points != 90 {
		t.Errorf("2019 champion = %+v, want flamengo 90", s19.Champion)
	}
	if s18.Matches != 380 || s19.Matches != 380 {
		t.Errorf("season match counts = %d/%d, want 380/380", s18.Matches, s19.Matches)
	}
}

func TestSampleQuestions_DataCoverage(t *testing.T) {
	st := mustStore(t)

	// "All 6 CSV files are loadable and queryable."
	if len(st.Datasets) != 6 {
		t.Errorf("datasets = %d, want 6", len(st.Datasets))
	}
	for _, d := range st.Datasets {
		if d.ID == "" || d.File == "" {
			t.Errorf("dataset entry missing identity: %+v", d)
		}
		if d.ID == DatasetFifa {
			if len(st.Players) == 0 {
				t.Errorf("FIFA dataset loaded no players")
			}
			continue
		}
		if d.Matches == 0 {
			t.Errorf("dataset %s loaded no matches", d.ID)
		}
		// Queryable: a search restricted to it returns matches.
		matches, total := st.SearchMatches(MatchFilter{Dataset: d.ID, Limit: 1})
		if total == 0 || len(matches) == 0 {
			t.Errorf("dataset %s not queryable", d.ID)
		}
	}
}

func TestSampleQuestions_QueryPerformance(t *testing.T) {
	st := mustStore(t)

	// "Simple lookups respond in < 2 seconds."
	start := time.Now()
	if _, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Fluminense", Dataset: DatasetBrasileirao}); err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	if _, err := st.TeamStats(TeamStatsQuery{Team: "Corinthians", Season: 2022, Venue: "home"}); err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	players, _ := st.SearchPlayers(PlayerFilter{Name: "Neymar", Limit: 20})
	if len(players) == 0 {
		t.Errorf("Neymar lookup returned nothing")
	}
	if elapsed := time.Since(start); elapsed > 2*time.Second {
		t.Errorf("simple lookups took %v, want < 2s", elapsed)
	}

	// "Aggregate queries respond in < 5 seconds."
	start = time.Now()
	if _, err := st.AggregateStats("", "", 0); err != nil { // all datasets
		t.Fatalf("AggregateStats: %v", err)
	}
	_ = st.BiggestWins("", "", 0, 10)
	if elapsed := time.Since(start); elapsed > 5*time.Second {
		t.Errorf("aggregate queries took %v, want < 5s", elapsed)
	}
}
