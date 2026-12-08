package store

import (
	"strings"
	"testing"
)

// Feature: Match Queries
//
// Scenario: Find matches between two teams (Gherkin from the spec)
//   Given the match data is loaded
//   When I search for matches between "Flamengo" and "Fluminense"
//   Then I should receive a list of matches
//   And each match should have date, scores, and competition

func TestMatchQueries_FlamengoVsFluminense(t *testing.T) {
	st := mustStore(t)

	res, err := st.HeadToHead(H2HQuery{TeamA: "Flamengo", TeamB: "Fluminense", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("HeadToHead: %v", err)
	}
	// Oracle: 22 meetings in the Brasileirão dataset, 9 wins each, 4 draws.
	if res.Total != 22 || res.WinsA != 9 || res.WinsB != 9 || res.Draws != 4 {
		t.Errorf("H2H = total %d, A %d, B %d, draws %d; want 22/9/9/4",
			res.Total, res.WinsA, res.WinsB, res.Draws)
	}
	if res.WinsA+res.WinsB+res.Draws != res.Total {
		t.Errorf("W+D+L (%d) != total (%d)", res.WinsA+res.WinsB+res.Draws, res.Total)
	}
	// Every returned match carries date, scores and competition.
	for _, m := range res.Recent {
		if m.Date == "" || m.Competition == "" {
			t.Errorf("match missing date/competition: %+v", m)
		}
		if m.HomeGoals == nil || m.AwayGoals == nil {
			t.Errorf("unexpected nil score in H2H: %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}
	// Newest first: the last Fla-Flu meeting is 2022-09-18 (Flamengo 1-2 Fluminense).
	if len(res.Recent) == 0 || res.Recent[0].Date != "2022-09-18" {
		t.Errorf("most recent meeting = %v, want 2022-09-18", res.Recent[0].Date)
	}
}

func TestMatchQueries_SearchByTeamAndSeason(t *testing.T) {
	st := mustStore(t)

	// "What matches did Palmeiras play in 2019?" (Brasileirão dataset)
	matches, total := st.SearchMatches(MatchFilter{Team: "Palmeiras", Season: 2019, Dataset: DatasetBrasileirao, Limit: 100})
	if total != 38 {
		t.Errorf("Palmeiras 2019: %d matches, want 38", total)
	}
	ref := NormalizeTeam("Palmeiras")
	for _, m := range matches {
		if !ref.Matches(m.Home) && !ref.Matches(m.Away) {
			t.Errorf("result does not involve Palmeiras: %s vs %s", m.HomeTeam, m.AwayTeam)
		}
		if m.Season != 2019 {
			t.Errorf("result outside season: %s vs %s (%d)", m.HomeTeam, m.AwayTeam, m.Season)
		}
	}
	// Newest first ordering.
	for i := 1; i < len(matches); i++ {
		if matches[i-1].Date != "" && matches[i].Date != "" && matches[i-1].Date < matches[i].Date {
			t.Fatalf("results not sorted newest-first at %d: %s then %s", i, matches[i-1].Date, matches[i].Date)
		}
	}
}

func TestMatchQueries_SearchByTeamNameVariation(t *testing.T) {
	st := mustStore(t)

	// "Palmeiras-SP", "Palmeiras - SP" and "Palmeiras" must find the same matches.
	var totals []int
	for _, name := range []string{"Palmeiras", "Palmeiras-SP", "Palmeiras - SP", "palmeiras"} {
		_, total := st.SearchMatches(MatchFilter{Team: name, Season: 2019, Dataset: DatasetBrasileirao})
		totals = append(totals, total)
	}
	for _, total := range totals {
		if total != 38 {
			t.Errorf("name variation gave %d matches, want 38 (totals: %v)", total, totals)
		}
	}
}

func TestMatchQueries_SearchByCompetitionAndSeason(t *testing.T) {
	st := mustStore(t)

	// Copa do Brasil 2019: 120 matches in the cup dataset.
	_, total := st.SearchMatches(MatchFilter{Competition: "Copa do Brasil", Season: 2019, Dataset: DatasetCopaDoBrasil})
	if total != 120 {
		t.Errorf("Copa do Brasil 2019: %d matches, want 120", total)
	}

	// Competition alias: "Brasileirão" matches the Brasileirão label across datasets.
	_, total = st.SearchMatches(MatchFilter{Competition: "Brasileirão", Season: 2019})
	// 380 (brasileirao) + 380 (historico) + 380 (br_football Serie A) = 1140.
	if total != 1140 {
		t.Errorf("Brasileirão 2019 across datasets: %d matches, want 1140", total)
	}

	// "Serie B" only matches the BR-Football dataset's Série B.
	_, total = st.SearchMatches(MatchFilter{Competition: "Serie B", Season: 2019})
	if total != 378 {
		t.Errorf("Série B 2019: %d matches, want 378", total)
	}
}

func TestMatchQueries_DateRange(t *testing.T) {
	st := mustStore(t)

	matches, total := st.SearchMatches(MatchFilter{
		Dataset:  DatasetBrasileirao,
		DateFrom: "2019-01-01",
		DateTo:   "2019-12-31",
		Limit:    500,
	})
	if total != 380 {
		t.Errorf("Brasileirão 2019 by date range: %d, want 380", total)
	}
	for _, m := range matches {
		if m.Date < "2019-01-01" || m.Date > "2019-12-31" {
			t.Errorf("match outside range: %s", m.Date)
		}
	}
}

func TestMatchQueries_CupFinals(t *testing.T) {
	st := mustStore(t)

	// "Find all Copa do Brasil finals": rounds are numbered 1-8; round 8 is
	// the final (two legs). Oracle: 14 matches (7 seasons x 2 legs).
	_, total := st.SearchMatches(MatchFilter{Competition: "Copa do Brasil", Round: "8", Dataset: DatasetCopaDoBrasil})
	if total != 14 {
		t.Errorf("Copa do Brasil round 8 (finals): %d matches, want 14", total)
	}

	// Libertadores 2018 final: Boca Juniors vs River Plate, two legs.
	matches, total := st.SearchMatches(MatchFilter{
		Competition: "Libertadores", Season: 2018, Stage: "final", Dataset: DatasetLibertadores,
	})
	if total != 2 {
		t.Fatalf("Libertadores 2018 final: %d matches, want 2", total)
	}
	teams := map[string]bool{}
	for _, m := range matches {
		teams[m.Home.Base] = true
		teams[m.Away.Base] = true
	}
	if !teams["boca juniors"] || !teams["river plate"] {
		t.Errorf("2018 final teams = %v, want Boca Juniors and River Plate", teams)
	}
}

func TestMatchQueries_OpponentFilter(t *testing.T) {
	st := mustStore(t)

	// team + opponent narrows to meetings between the two clubs.
	matches, total := st.SearchMatches(MatchFilter{
		Team: "Flamengo", Opponent: "Fluminense", Dataset: DatasetBrasileirao, Limit: 100,
	})
	if total != 22 {
		t.Errorf("Flamengo vs Fluminense search: %d, want 22", total)
	}
	fla, flu := NormalizeTeam("Flamengo"), NormalizeTeam("Fluminense")
	for _, m := range matches {
		pair := (fla.Matches(m.Home) && flu.Matches(m.Away)) || (flu.Matches(m.Home) && fla.Matches(m.Away))
		if !pair {
			t.Errorf("non-meeting in results: %s vs %s", m.HomeTeam, m.AwayTeam)
		}
	}
}

func TestMatchQueries_VenueFilter(t *testing.T) {
	st := mustStore(t)

	_, homeTotal := st.SearchMatches(MatchFilter{Team: "Corinthians", Season: 2019, Venue: "home", Dataset: DatasetBrasileirao})
	_, awayTotal := st.SearchMatches(MatchFilter{Team: "Corinthians", Season: 2019, Venue: "away", Dataset: DatasetBrasileirao})
	_, allTotal := st.SearchMatches(MatchFilter{Team: "Corinthians", Season: 2019, Dataset: DatasetBrasileirao})
	if homeTotal+awayTotal != allTotal {
		t.Errorf("home (%d) + away (%d) != all (%d)", homeTotal, awayTotal, allTotal)
	}
	if allTotal != 38 {
		t.Errorf("Corinthians 2019: %d, want 38", allTotal)
	}
}

// Feature: Team Queries
//
// Scenario: Get team statistics (Gherkin from the spec)
//   Given the match data is loaded
//   When I request statistics for "Palmeiras" in season "2019"
//   Then I should receive wins, losses, draws, and goals

func TestTeamQueries_SeasonRecord(t *testing.T) {
	st := mustStore(t)

	res, err := st.TeamStats(TeamStatsQuery{Team: "Palmeiras", Season: 2019, Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	// Oracle: 38 matches, 21W 11D 6L, 61 goals for, 32 against.
	r := res.Record
	if r.Matches != 38 || r.Wins != 21 || r.Draws != 11 || r.Losses != 6 || r.GoalsFor != 61 || r.GoalsAgainst != 32 {
		t.Errorf("Palmeiras 2019 = %+v, want 38 matches 21/11/6 61/32", r)
	}
	if got := r.WinRatePct(); got != 55.3 {
		t.Errorf("win rate = %v, want 55.3", got)
	}
}

func TestTeamQueries_HomeRecord(t *testing.T) {
	st := mustStore(t)

	// "What is Corinthians' home record in 2019?"
	res, err := st.TeamStats(TeamStatsQuery{Team: "Corinthians", Season: 2019, Venue: "home", Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	// Oracle: 19 home matches, 10W 7D 2L, 25 scored, 13 conceded.
	r := res.Record
	if r.Matches != 19 || r.Wins != 10 || r.Draws != 7 || r.Losses != 2 || r.GoalsFor != 25 || r.GoalsAgainst != 13 {
		t.Errorf("Corinthians home 2019 = %+v, want 19 matches 10/7/2 25/13", r)
	}
}

func TestTeamQueries_ByCompetitionAndSeason(t *testing.T) {
	st := mustStore(t)

	// Palmeiras 2019 across all datasets includes per-competition breakdown.
	res, err := st.TeamStats(TeamStatsQuery{Team: "Palmeiras", Season: 2019})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	if len(res.ByCompetition) == 0 {
		t.Fatalf("expected per-competition breakdown")
	}
	// The Brasileirão datasets contribute 38 scored matches each.
	bras := res.ByCompetition[CompBrasileirao]
	if bras.Matches != 76 { // brasileirao (38) + br_football Serie A (38)
		t.Errorf("Brasileirão Serie A 2019 breakdown = %+v, want 76 matches", bras)
	}
	hist := res.ByCompetition[CompHistorico]
	if hist.Matches != 38 {
		t.Errorf("histórico 2019 breakdown = %+v, want 38 matches", hist)
	}
	// Per-season breakdown present and descending.
	if len(res.BySeason) == 0 || res.BySeason[0].Season != 2019 {
		t.Errorf("expected 2019 first in by_season, got %+v", res.BySeason)
	}
}

func TestTeamQueries_NoScoreSkipped(t *testing.T) {
	st := mustStore(t)

	// Chapecoense 2016 has exactly one NA-score match (round 38 vs Atlético-MG).
	res, err := st.TeamStats(TeamStatsQuery{Team: "Chapecoense", Season: 2016, Dataset: DatasetBrasileirao})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	if res.SkippedNoScore != 1 {
		t.Errorf("skipped_no_score = %d, want 1", res.SkippedNoScore)
	}
	if res.Record.Matches != 37 {
		t.Errorf("scored matches = %d, want 37", res.Record.Matches)
	}
}

func TestTeamQueries_ListTeams(t *testing.T) {
	st := mustStore(t)

	teams := st.ListTeams("", DatasetBrasileirao, 0)
	if len(teams) != 36 {
		t.Errorf("Brasileirão dataset teams = %d, want 36", len(teams))
	}
	var palmeiras *TeamInfo
	for i := range teams {
		if teams[i].Key == "palmeiras" {
			palmeiras = &teams[i]
		}
	}
	if palmeiras == nil {
		t.Fatalf("palmeiras not in team list")
	}
	if palmeiras.DisplayName != "Palmeiras-SP" {
		t.Errorf("display name = %q, want Palmeiras-SP", palmeiras.DisplayName)
	}
	if palmeiras.Matches != 380 {
		// Data quirk: the 2013 season in Brasileirao_Matches.csv contains no
		// Palmeiras fixtures, so 10 seasons x 38 = 380 appearances.
		t.Errorf("palmeiras matches = %d, want 380", palmeiras.Matches)
	}
}

// Feature: Competition Queries

func TestCompetitionQueries_Standings2019(t *testing.T) {
	st := mustStore(t)

	// "Who won the 2019 Brasileirão?"
	rows, ds, err := st.Standings("Brasileirão Serie A", 2019, "")
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if ds != DatasetBrasileirao {
		t.Errorf("dataset resolved to %q, want brasileirao", ds)
	}
	if len(rows) != 20 {
		t.Fatalf("standings rows = %d, want 20", len(rows))
	}
	// Oracle (matches the spec's example): Flamengo champion on 90 pts.
	top := rows[0]
	if top.Team != "Flamengo-RJ" || top.Points != 90 || top.Wins != 28 || top.Draws != 6 || top.Losses != 4 ||
		top.GoalsFor != 86 || top.GoalsAgainst != 37 {
		t.Errorf("champion = %+v, want Flamengo-RJ 90pts 28/6/4 86/37", top)
	}
	// Palmeiras edges Santos on goal difference for second (both 74).
	if rows[1].Key != "palmeiras" || rows[1].Points != 74 || rows[1].GoalDiff != 29 {
		t.Errorf("2nd = %+v, want palmeiras 74pts +29", rows[1])
	}
	if rows[2].Key != "santos" || rows[2].Points != 74 || rows[2].GoalDiff != 27 {
		t.Errorf("3rd = %+v, want santos 74pts +27", rows[2])
	}
	if rows[3].Key != "gremio" || rows[3].Points != 65 {
		t.Errorf("4th = %+v, want gremio 65pts", rows[3])
	}
	// Every team played 38.
	for _, row := range rows {
		if row.Played != 38 {
			t.Errorf("%s played %d, want 38", row.Team, row.Played)
		}
	}
}

func TestCompetitionQueries_StandingsHistorical(t *testing.T) {
	st := mustStore(t)

	// "Brasileirão" infers the primary dataset (2012-2022); season 2003 is
	// only in the historical dataset. The error must say so and point at it.
	_, _, err := st.Standings("Brasileirão", 2003, "")
	if err == nil {
		t.Fatalf("expected coverage error for season 2003 in brasileirao")
	}
	if !strings.Contains(err.Error(), "2003") || !strings.Contains(err.Error(), DatasetHistorico) {
		t.Errorf("error should mention the season and the covering dataset: %v", err)
	}
}

func TestCompetitionQueries_SerieA2023Coverage(t *testing.T) {
	st := mustStore(t)

	// "Which team scored the most goals in Serie A 2023?" — "Serie A" alone
	// infers the 2012-2022 file, so season 2023 must produce a recoverable
	// error naming br_football.
	_, _, err := st.Standings("Serie A", 2023, "")
	if err == nil || !strings.Contains(err.Error(), DatasetBRFootball) {
		t.Errorf("expected coverage error pointing at br_football, got %v", err)
	}

	// With the dataset made explicit the question is answerable.
	rows, ds, err := st.Standings("Brasileirão Serie A", 2023, DatasetBRFootball)
	if err != nil {
		t.Fatalf("Standings 2023: %v", err)
	}
	if ds != DatasetBRFootball || len(rows) != 20 {
		t.Fatalf("rows = %d (ds %q), want 20 (br_football)", len(rows), ds)
	}
	// Oracle: Gremio top scored with 63 goals; Palmeiras 61; Botafogo 58.
	best := rows[0]
	for _, r := range rows[1:] {
		if r.GoalsFor > best.GoalsFor {
			best = r
		}
	}
	if best.Key != "gremio" || best.GoalsFor != 63 {
		t.Errorf("top scorer team = %s (%d), want gremio 63", best.Team, best.GoalsFor)
	}
}

func TestCompetitionQueries_StandingsHistoricalExplicit(t *testing.T) {
	st := mustStore(t)

	rows, ds, err := st.Standings("Brasileirão", 2003, DatasetHistorico)
	if err != nil {
		t.Fatalf("Standings: %v", err)
	}
	if ds != DatasetHistorico {
		t.Errorf("dataset = %q, want historico", ds)
	}
	if len(rows) == 0 {
		t.Fatalf("no standings rows for 2003")
	}
	// Oracle: Cruzeiro top on 100 points (31W 7D 8L, 102/47, 46 games).
	top := rows[0]
	if top.Key != "cruzeiro" || top.Points != 100 || top.Wins != 31 || top.GoalsFor != 102 {
		t.Errorf("2003 champion = %+v, want cruzeiro 100pts 31W 102GF", top)
	}
}

func TestCompetitionQueries_StandingsRequireSeason(t *testing.T) {
	st := mustStore(t)

	if _, _, err := st.Standings("Brasileirão", 0, ""); err == nil {
		t.Errorf("standings without season should fail")
	}
}

func TestCompetitionQueries_StandingsRequireSingleDataset(t *testing.T) {
	st := mustStore(t)

	// An unresolvable competition with no dataset must not silently mix sources.
	if _, _, err := st.Standings("mystery cup", 2019, ""); err == nil {
		t.Errorf("standings with unresolvable source should fail")
	}
}

// Feature: Statistical Analysis

func TestStatistics_BrasileiraoDataset(t *testing.T) {
	st := mustStore(t)

	stats, err := st.AggregateStats("", DatasetBrasileirao, 0)
	if err != nil {
		t.Fatalf("AggregateStats: %v", err)
	}
	// Oracle: 4180 total, 4098 scored, avg 2.36, 1996 home wins (48.7%),
	// 1112 draws (27.1%), 990 away wins (24.2%).
	if stats.TotalMatches != 4180 || stats.WithScore != 4098 || stats.WithoutScore != 82 {
		t.Errorf("totals = %+v, want 4180/4098/82", stats)
	}
	if stats.AverageGoalsPerMatch != 2.36 {
		t.Errorf("avg goals = %v, want 2.36", stats.AverageGoalsPerMatch)
	}
	if stats.HomeWins != 1996 || stats.Draws != 1112 || stats.AwayWins != 990 {
		t.Errorf("W/D/A = %d/%d/%d, want 1996/1112/990", stats.HomeWins, stats.Draws, stats.AwayWins)
	}
	if stats.HomeWinRatePct != 48.7 || stats.DrawRatePct != 27.1 || stats.AwayWinRatePct != 24.2 {
		t.Errorf("rates = %v/%v/%v, want 48.7/27.1/24.2", stats.HomeWinRatePct, stats.DrawRatePct, stats.AwayWinRatePct)
	}
	// Best home record: Atlético-MG 131/205 = 63.9%.
	if len(stats.BestHomeTeams) == 0 {
		t.Fatalf("no best home teams computed")
	}
	best := stats.BestHomeTeams[0]
	if best.Key != "atletico" || best.Qualifier != "MG" || best.Wins != 131 || best.Games != 205 || best.WinRatePct != 63.9 {
		t.Errorf("best home = %+v, want atletico/MG 131/205 63.9%%", best)
	}
	// Best away record: Palmeiras 69/186 = 37.1%.
	if len(stats.BestAwayTeams) == 0 {
		t.Fatalf("no best away teams computed")
	}
	bestAway := stats.BestAwayTeams[0]
	if bestAway.Key != "palmeiras" || bestAway.Wins != 69 || bestAway.Games != 186 || bestAway.WinRatePct != 37.1 {
		t.Errorf("best away = %+v, want palmeiras 69/186 37.1%%", bestAway)
	}
	// Biggest win: Atlético-MG 6-0 Figueirense on 2012-10-06.
	if stats.BiggestWin == nil {
		t.Fatalf("no biggest win")
	}
	bw := stats.BiggestWin
	if bw.Home.Base != "atletico" || *bw.HomeGoals != 6 || bw.Away.Base != "figueirense" || *bw.AwayGoals != 0 || bw.Date != "2012-10-06" {
		t.Errorf("biggest win = %s %d-%d %s %s, want atletico 6-0 figueirense 2012-10-06",
			bw.HomeTeam, *bw.HomeGoals, *bw.AwayGoals, bw.AwayTeam, bw.Date)
	}
}

func TestStatistics_OtherDatasets(t *testing.T) {
	st := mustStore(t)

	cases := []struct {
		dataset            string
		withScore, avgX100 int
		hw, dr, aw         int
	}{
		{DatasetCopaDoBrasil, 1321, 241, 579, 350, 392},
		{DatasetLibertadores, 1253, 255, 639, 295, 319},
		{DatasetBRFootball, 10296, 228, 4838, 2934, 2524},
		{DatasetHistorico, 6886, 261, 3488, 1795, 1603},
	}
	for _, tc := range cases {
		stats, err := st.AggregateStats("", tc.dataset, 0)
		if err != nil {
			t.Fatalf("%s: %v", tc.dataset, err)
		}
		if stats.WithScore != tc.withScore {
			t.Errorf("%s: withScore %d, want %d", tc.dataset, stats.WithScore, tc.withScore)
		}
		avg := int(stats.AverageGoalsPerMatch*100 + 0.5)
		if avg != tc.avgX100 {
			t.Errorf("%s: avg goals %v (x100=%d), want %d", tc.dataset, stats.AverageGoalsPerMatch, avg, tc.avgX100)
		}
		if stats.HomeWins != tc.hw || stats.Draws != tc.dr || stats.AwayWins != tc.aw {
			t.Errorf("%s: W/D/A %d/%d/%d, want %d/%d/%d", tc.dataset,
				stats.HomeWins, stats.Draws, stats.AwayWins, tc.hw, tc.dr, tc.aw)
		}
	}
}

func TestStatistics_BiggestWins(t *testing.T) {
	st := mustStore(t)

	// Per dataset oracles.
	cases := []struct {
		dataset    string
		home, away string
		hg, ag     int
		date       string
	}{
		{DatasetBrasileirao, "atletico", "figueirense", 6, 0, "2012-10-06"},
		{DatasetCopaDoBrasil, "sao paulo", "4 julho", 9, 1, "2021-06-08"},
		{DatasetLibertadores, "river plate", "jorge wilstermann", 8, 0, "2017-09-21"},
	}
	for _, tc := range cases {
		wins := st.BiggestWins("", tc.dataset, 0, 1)
		if len(wins) != 1 {
			t.Fatalf("%s: no biggest win", tc.dataset)
		}
		w := wins[0]
		if w.Home.Base != tc.home || w.Away.Base != tc.away ||
			*w.HomeGoals != tc.hg || *w.AwayGoals != tc.ag || w.Date != tc.date {
			t.Errorf("%s biggest win = %s %d-%d %s (%s), want %s %d-%d %s (%s)",
				tc.dataset, w.HomeTeam, *w.HomeGoals, *w.AwayGoals, w.AwayTeam, w.Date,
				tc.home, tc.hg, tc.ag, tc.away, tc.date)
		}
	}

	// Across all datasets the top victory is São Paulo 9-1 4 de Julho
	// (margin 8, more total goals than River Plate 8-0).
	all := st.BiggestWins("", "", 0, 3)
	if len(all) == 0 || all[0].Home.Base != "sao paulo" || *all[0].HomeGoals != 9 {
		t.Errorf("overall biggest wins top entry = %+v, want São Paulo 9-1", all)
	}
}

func TestStatistics_SeasonSummary(t *testing.T) {
	st := mustStore(t)

	sum, err := st.SeasonSummary("Brasileirão Serie A", 2019, "")
	if err != nil {
		t.Fatalf("SeasonSummary: %v", err)
	}
	if sum.Champion == nil || sum.Champion.Key != "flamengo" || sum.Champion.Points != 90 {
		t.Errorf("2019 champion = %+v, want flamengo 90", sum.Champion)
	}
	if sum.Matches != 380 || sum.WithScore != 380 {
		t.Errorf("2019 matches = %d/%d, want 380/380", sum.Matches, sum.WithScore)
	}
	if len(sum.Top) != 5 {
		t.Errorf("top table length = %d, want 5", len(sum.Top))
	}

	// 2018 champion per the data: Palmeiras, 80 points.
	sum18, err := st.SeasonSummary("Brasileirão Serie A", 2018, "")
	if err != nil {
		t.Fatalf("SeasonSummary 2018: %v", err)
	}
	if sum18.Champion == nil || sum18.Champion.Key != "palmeiras" || sum18.Champion.Points != 80 {
		t.Errorf("2018 champion = %+v, want palmeiras 80", sum18.Champion)
	}
}

func TestResolveDataset_Aliases(t *testing.T) {
	cases := map[string]struct {
		competition string
		dataset     string
		want        string
		wantErr     bool
	}{
		"explicit id":       {competition: "", dataset: "brasileirao", want: DatasetBrasileirao},
		"explicit alias":    {competition: "", dataset: "Serie_A", want: DatasetBrasileirao},
		"explicit filename": {competition: "", dataset: "BR-Football-Dataset.csv", want: DatasetBRFootball},
		"from serie a":      {competition: "Brasileirão Serie A", dataset: "", want: DatasetBrasileirao},
		"from brasileiro":   {competition: "Campeonato Brasileiro", dataset: "", want: DatasetBrasileirao},
		"from copa":         {competition: "Copa do Brasil", dataset: "", want: DatasetCopaDoBrasil},
		"from libertadores": {competition: "Libertadores", dataset: "", want: DatasetLibertadores},
		"from serie b":      {competition: "Série B", dataset: "", want: DatasetBRFootball},
		"unknown dataset":   {competition: "", dataset: "nope", wantErr: true},
		"nothing to infer":  {competition: "", dataset: "", wantErr: true},
	}
	for name, tc := range cases {
		got, err := ResolveDataset(tc.competition, tc.dataset)
		if tc.wantErr {
			if err == nil {
				t.Errorf("%s: expected error, got %q", name, got)
			}
			continue
		}
		if err != nil || got != tc.want {
			t.Errorf("%s: ResolveDataset(%q,%q) = %q, %v; want %q", name, tc.competition, tc.dataset, got, err, tc.want)
		}
	}
}
