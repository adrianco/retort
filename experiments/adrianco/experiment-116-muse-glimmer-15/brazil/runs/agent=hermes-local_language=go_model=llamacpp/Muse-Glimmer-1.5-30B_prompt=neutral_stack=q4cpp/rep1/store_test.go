package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// writeFixture creates a temp data dir with the six CSV files in the exact
// shapes of the Kaggle datasets (headers, suffixes, date formats, floats).
func writeFixture(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	files := map[string]string{
		"Brasileirao_Matches.csv": `"datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"` + "\n" +
			`2019-05-01 18:30:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2019,1` + "\n" +
			`2019-05-08 18:30:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",0,0,2019,2` + "\n" +
			`2019-05-15 18:30:00,"Palmeiras-SP","SP","Flamengo-RJ","RJ",1,3,2019,3` + "\n" +
			`2019-05-22 18:30:00,"Sport Club Corinthians Paulista","SP","Palmeiras-SP","SP",0,1,2019,4` + "\n" +
			`2019-05-29 18:30:00,"Flamengo-RJ","RJ","Corinthians-SP","SP",2,0,2019,5` + "\n",
		"Brazilian_Cup_Matches.csv": `"round","datetime","home_team","away_team","home_goal","away_goal","season"` + "\n" +
			`"8",2019-09-01 20:00:00,"Flamengo - RJ","São Paulo - SP",2,0,2019` + "\n",
		"Libertadores_Matches.csv": `"datetime","home_team","away_team","home_goal","away_goal","season","stage"` + "\n" +
			`2019-11-23 19:00:00,"Flamengo","River Plate",2,1,2019,"final"` + "\n",
		"BR-Football-Dataset.csv": "tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners\n" +
			"Serie A,Flamengo,1.0,0.0,Sao Paulo,2.0,3.0,75.0,80.0,8.0,6.0,20:00:00,2020-03-01,0.0,0.0,DRAW,LOST,5.0\n" +
			"Serie B,Chapecoense,0.0,1.0,Athletico-PR,1.0,2.0,60.0,70.0,5.0,9.0,18:30:00,2020-03-02,0.0,-1.0,DRAW,WON,3.0\n",
		"novo_campeonato_brasileiro.csv": "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\r\n" +
			"2019.01.0001,29/03/2019,2019,1,Flamengo,Botafogo,3,0,RJ,RJ,Mandante,Maracanã,\r\n",
		"fifa_data.csv": "\ufeff,ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Height,Weight,Preferred Foot,Value,Wage\n" +
			"0,1,Neymar Jr,26,Brazil,92,93,Paris Saint-Germain,LW,10,5'7,150lbs,Right,€118.5M,€290K\n" +
			"1,2,Gabriel Barbosa,27,Brazil,81,83,Flamengo,ST,9,6'1,180lbs,Right,€20M,€100K\n" +
			"2,3,Test Striker,24,Brazil,75,80,São Paulo FC,ST,9,5'11,170lbs,Left,€5M,€20K\n" +
			"3,4,Test Goalie,30,Brazil,80,81,São Paulo FC,GK,1,6'3,190lbs,Right,€8M,€30K\n" +
			"4,5,Foreign Star,28,Argentina,90,90,FC Barcelona,ST,9,5'11,180lbs,Right,€90M,€400K\n",
	}
	for name, content := range files {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	return dir
}

func loadFixture(t *testing.T) *Store {
	t.Helper()
	s, err := Load(writeFixture(t))
	if err != nil {
		t.Fatalf("Load: %v", err)
	}
	return s
}

func TestNormalizeTeamSuffixesAndAccents(t *testing.T) {
	cases := []struct{ in, key, display string }{
		{"Palmeiras-SP", "palmeiras", "Palmeiras"},
		{"Flamengo - RJ", "flamengo", "Flamengo"},
		{"Sport Club Corinthians Paulista", "corinthians", "Corinthians"},
		{"São Paulo", "sao paulo", "São Paulo"},
		{"Sao Paulo", "sao paulo", "São Paulo"},
		{"Nacional (URU)", "nacional", "Nacional"},
		{"Athletico-PR", "athletico paranaense", "Athletico Paranaense"},
		{"Grêmio", "gremio", "Grêmio"},
	}
	for _, c := range cases {
		k, d := NormalizeTeam(c.in)
		if k != c.key || d != c.display {
			t.Errorf("NormalizeTeam(%q) = %q, %q; want %q, %q", c.in, k, d, c.key, c.display)
		}
	}
	if !TeamMatches("São Paulo", "Sao Paulo") || !TeamMatches("Corinthians", "Sport Club Corinthians Paulista") {
		t.Error("TeamMatches should bridge accents and legal names")
	}
}

func TestParseDateFormats(t *testing.T) {
	for _, in := range []string{"2023-09-24", "2012-05-19 18:30:00", "29/03/2003", "2023-09-24T20:00:00Z"} {
		if _, err := ParseDate(in); err != nil {
			t.Errorf("ParseDate(%q): %v", in, err)
		}
	}
	if _, err := ParseDate("not a date"); err == nil {
		t.Error("expected error for bad date")
	}
	if n, ok := ParseInt("1.0"); !ok || n != 1 {
		t.Errorf("ParseInt(1.0) = %d, %v", n, ok)
	}
}

func TestLoadAllSixFiles(t *testing.T) {
	s := loadFixture(t)
	// 5 Brasileirao + 1 Cup + 1 Libertadores + 2 BR-Football + 1 novo = 10 matches
	if len(s.Matches) != 10 {
		t.Fatalf("got %d matches, want 9", len(s.Matches))
	}
	if len(s.Players) != 5 {
		t.Fatalf("got %d players, want 5", len(s.Players))
	}
	// BR-Football float goals and novo DD/MM/YYYY date must parse.
	if s.Matches[0].Season != 2019 {
		t.Errorf("first match season = %d, want 2019 (sorted by date)", s.Matches[0].Season)
	}
	found := false
	for _, m := range s.Matches {
		if m.Source == "novo_campeonato_brasileiro.csv" && m.HomeGoals == 3 && m.Date.Day() == 29 {
			found = true
		}
	}
	if !found {
		t.Error("novo_campeonato_brasileiro.csv row not parsed correctly")
	}
}

func TestHeadToHead(t *testing.T) {
	s := loadFixture(t)
	h := s.HeadToHead("Flamengo", "Fluminense")
	if h.Matches != 2 || h.WinsA != 1 || h.WinsB != 0 || h.Draws != 1 {
		t.Fatalf("H2H = %+v, want 2 matches, 1 win, 1 draw", h)
	}
	// Suffix form of the same teams must find the same matches.
	if h2 := s.HeadToHead("Flamengo-RJ", "Fluminense"); h2.Matches != 2 {
		t.Errorf("suffixed H2H found %d matches, want 2", h2.Matches)
	}
}

func TestTeamStatsHomeOnly(t *testing.T) {
	s := loadFixture(t)
	r := s.TeamStats("Corinthians", 2019, "Brasileirão", true, false)
	// Only the Corinthians home match (0-1 vs Palmeiras).
	if r.Matches != 1 || r.Losses != 1 || r.GoalsAgainst != 1 {
		t.Fatalf("stats = %+v", r)
	}
	// All matches for Flamengo in 2019 (Brasileirão group includes Serie A only for 2020 here).
	r = s.TeamStats("Flamengo", 2019, "Brasileirão", false, false)
	if r.Matches < 5 || r.Wins != 4 {
		t.Fatalf("Flamengo 2019 stats = %+v", r)
	}
}

func TestStandings(t *testing.T) {
	s := loadFixture(t)
	st := s.Standings("Brasileirão", 2019)
	if len(st) == 0 {
		t.Fatal("no standings")
	}
	// Flamengo: 4 wins, 1 draw across Brasileirao+novo = 5 played, 4W 1D.
	top := st[0]
	if top.Team != "Flamengo" || top.Points != 13 {
		t.Fatalf("top standing = %+v, want Flamengo 10 pts", top)
	}
	if st[0].GoalDifference <= st[len(st)-1].GoalDifference {
		// sanity only: ordering already asserted by points
	}
}

func TestCompetitionStatsAndBiggestWins(t *testing.T) {
	s := loadFixture(t)
	cs := s.CompetitionStats("Brasileirão", 2019)
	if cs.Matches == 0 || cs.AvgGoals <= 0 || cs.HomeWins+cs.AwayWins+cs.Draws != cs.Matches {
		t.Fatalf("competition stats = %+v", cs)
	}
	bw := s.BiggestWins("Brasileirão", 10)
	if len(bw) == 0 || bw[0].Margin() != 3 { // 3-0 Flamengo-Botafogo
		t.Fatalf("biggest wins = %+v", bw)
	}
}

func TestSearchPlayers(t *testing.T) {
	s := loadFixture(t)
	br := s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 10})
	if len(br) != 4 || br[0].Name != "Neymar Jr" {
		t.Fatalf("Brazilian players = %+v", br)
	}
	fwd := s.SearchPlayers(PlayerQuery{Club: "São Paulo", Position: "forward"})
	if len(fwd) != 1 || fwd[0].Name != "Test Striker" {
		t.Fatalf("São Paulo forwards = %+v", fwd)
	}
	if got := s.SearchPlayers(PlayerQuery{Name: "Gabriel Barbosa"}); len(got) != 1 {
		t.Fatalf("Gabriel Barbosa search = %+v", got)
	}
	if got := s.SearchPlayers(PlayerQuery{MinOverall: 90}); len(got) != 2 {
		t.Fatalf("min overall 90 = %+v", got)
	}
}

func TestDerbies(t *testing.T) {
	s := loadFixture(t)
	d := s.Derbies(2019, "")
	if len(d) != 4 { // Fla-Flu x2, Flamengo-Botafogo, Corinthians-Palmeiras
		t.Fatalf("derbies = %d, want 4", len(d))
	}
}

func TestSearchMatchesDateRangeAndCompetition(t *testing.T) {
	s := loadFixture(t)
	ms := s.SearchMatches(MatchQuery{Team: "Flamengo", From: "2019-05-10", To: "2019-05-20", Limit: 20})
	if len(ms) != 1 || ms[0].AwayTeam != "Flamengo" {
		t.Fatalf("date-range search = %+v", ms)
	}
	if ms := s.SearchMatches(MatchQuery{Competition: "Copa Libertadores", Limit: 20}); len(ms) != 1 {
		t.Fatalf("Libertadores search = %d, want 1", len(ms))
	}
	// Brasileirão group matches the Serie A row from BR-Football too.
	if ms := s.SearchMatches(MatchQuery{Competition: "Serie A", Season: 2020, Limit: 20}); len(ms) != 1 {
		t.Fatalf("Serie A 2020 = %d, want 1", len(ms))
	}
}

func TestAnswerQuestionSampleQuestions(t *testing.T) {
	s := loadFixture(t)
	cases := []struct{ q, want string }{
		{"Flamengo vs Fluminense", "Head-to-head"},
		{"When did Flamengo last play Corinthians?", "Most recent"},
		{"Who won the 2019 Brasileirão?", "Champion"},
		{"What is the average goals per match in the Brasileirão in 2019?", "Average goals per match"},
		{"Show me all derbies in 2019", "Derbies"},
		{"Top Brazilian players", "Neymar Jr"},
		{"Find all Brazilian players", "Neymar Jr"},
		{"Which team scored the most goals in the Brasileirão 2019?", "Top scoring"},
		{"Show me the biggest wins in the Brasileirão", "Biggest victories"},
		{"Who is Gabriel Barbosa?", "Gabriel Barbosa"},
		{"What competitions has Palmeiras played in?", "Palmeiras has played in"},
		{"Show forwards from São Paulo", "Test Striker"},
		{"What matches did Flamengo play in 2019?", "Flamengo"},
		{"Corinthians home record in 2019", "home"},
	}
	for _, c := range cases {
		ans := s.AnswerQuestion(c.q)
		if !strings.Contains(ans, c.want) {
			t.Errorf("AnswerQuestion(%q) = %q, want substring %q", c.q, ans, c.want)
		}
	}
}
