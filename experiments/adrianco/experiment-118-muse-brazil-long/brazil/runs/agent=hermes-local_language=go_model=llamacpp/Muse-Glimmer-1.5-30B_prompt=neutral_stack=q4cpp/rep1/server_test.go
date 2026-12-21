package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestNormalizeTeam(t *testing.T) {
	cases := map[string]string{
		"Palmeiras-SP":                    "palmeiras",
		"Palmeiras - SP":                  "palmeiras",
		"Flamengo-RJ":                     "flamengo",
		"Sport Club Corinthians Paulista": "corinthians",
		"São Paulo":                       "sao paulo",
		"Nacional (URU)":                  "nacional",
		"Grêmio":                          "gremio",
		"Athletico-PR":                    "atletico paranaense",
		"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ": "boavista sport club",
	}
	for in, want := range cases {
		if got := NormalizeTeam(in); got != want {
			t.Errorf("NormalizeTeam(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestParseDateFormats(t *testing.T) {
	for _, s := range []string{"2023-09-24", "29/03/2003", "2012-05-19 18:30:00"} {
		if _, ok := parseDate(s); !ok {
			t.Errorf("parseDate(%q) failed", s)
		}
	}
}

func TestCanonicalCompetition(t *testing.T) {
	if CanonicalCompetition("Brasileirão") != "Brasileirão" || CanonicalCompetition("libertadores") != "Copa Libertadores" {
		t.Fatal("competition canonicalisation failed")
	}
}

func fixtureStore(t *testing.T) *Store {
	t.Helper()
	dir := t.TempDir()
	files := map[string]string{
		"Brasileirao_Matches.csv": `"datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"` + "\n" +
			`2023-01-10,"Flamengo-RJ","RJ","Palmeiras-SP","SP",2,1,2023,1` + "\n" +
			`2023-01-20,"Palmeiras-SP","SP","Flamengo-RJ","RJ",0,0,2023,2` + "\n" +
			`2023-01-30,"Flamengo-RJ","RJ","Santos-SP","SP",3,0,2023,3` + "\n",
		"Brazilian_Cup_Matches.csv": `"round","datetime","home_team","away_team","home_goal","away_goal","season"` + "\n" +
			`"final",2023-02-05,"Flamengo","Palmeiras",1,0,2023` + "\n",
		"Libertadores_Matches.csv": `"datetime","home_team","away_team","home_goal","away_goal","season","stage"` + "\n" +
			`2023-02-10,"Flamengo","Boca Juniors",2,0,2023,"final"` + "\n",
		"BR-Football-Dataset.csv": `tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners` + "\n" +
			`Serie A,Flamengo,1.0,1.0,Palmeiras,3.0,4.0,75.0,104.0,8.0,13.0,20:00:00,2023-03-01,0.0,0.0,DRAW,DRAW,7.0` + "\n",
		"novo_campeonato_brasileiro.csv": `ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS` + "\n" +
			`1,10/01/2023,2023,1,Flamengo,Palmeiras,1,0,RJ,SP,Mandante,Maracanã,` + "\n",
		"fifa_data.csv": `,ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Height,Weight` + "\n" +
			`0,1,Neymar Jr,31,Brazil,92,93,Paris Saint-Germain,LW,10,5'9,150lbs` + "\n" +
			`1,2,Gabriel Barbosa,30,Brazil,80,82,Flamengo,ST,9,5'11,180lbs` + "\n" +
			`2,3,L. Messi,35,Argentina,94,94,FC Barcelona,RF,10,5'7,159lbs` + "\n",
	}
	for name, content := range files {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0644); err != nil {
			t.Fatal(err)
		}
	}
	st, err := LoadStore(dir)
	if err != nil {
		t.Fatal(err)
	}
	return st
}

func TestLoadAllFiles(t *testing.T) {
	st := fixtureStore(t)
	if len(st.Matches) != 7 || len(st.Players) != 3 {
		t.Fatalf("matches=%d players=%d, want 7 and 3", len(st.Matches), len(st.Players))
	}
	for f, want := range map[string]int{"Brasileirao_Matches.csv": 3, "Brazilian_Cup_Matches.csv": 1, "Libertadores_Matches.csv": 1, "BR-Football-Dataset.csv": 1, "novo_campeonato_brasileiro.csv": 1, "fifa_data.csv": 3} {
		if st.FileCounts[f] != want {
			t.Errorf("%s count %d want %d", f, st.FileCounts[f], want)
		}
	}
}

func TestHeadToHeadAndTeamStats(t *testing.T) {
	st := fixtureStore(t)
	h := st.HeadToHead("Flamengo", "Palmeiras", "", 0, 0)
	if h.Total != 5 || h.Team1Wins != 3 || h.Team2Wins != 0 || h.Draws != 2 {
		t.Fatalf("H2H: %+v", h)
	}
	stats := st.TeamStats("Flamengo", 2023, "Brasileirão", false, false)
	if stats.Matches != 3 || stats.Wins != 2 || stats.Draws != 1 || stats.GoalsFor != 5 {
		t.Fatalf("Flamengo stats: %+v", stats)
	}
	home := st.TeamStats("Palmeiras", 0, "", true, false)
	if home.Matches == 0 || home.Home == nil || home.Home.Matches != home.Matches {
		t.Fatalf("home-only stats: %+v", home)
	}
}

func TestStandingsAndDatasetStats(t *testing.T) {
	st := fixtureStore(t)
	rows := st.Standings("Brasileirão", 2023)
	if len(rows) != 3 || rows[0].Team != "Flamengo" || rows[0].Points != 7 {
		t.Fatalf("standings: %+v", rows)
	}
	d := st.DatasetStats("Brasileirão", 2023)
	if d.Matches != 3 || d.AvgGoals < 2.0 || d.AvgGoals > 2.1 {
		t.Fatalf("dataset stats: %+v", d)
	}
	if wins := st.BiggestWins("", 0, 1); len(wins) != 1 || wins[0].Margin() != 3 {
		t.Fatalf("biggest wins: %+v", wins)
	}
}

func TestPlayerSearch(t *testing.T) {
	st := fixtureStore(t)
	if ps := st.SearchPlayers(PlayerFilter{Name: "gabriel"}); len(ps) != 1 || ps[0].Club != "Flamengo" {
		t.Fatalf("name search: %+v", ps)
	}
	if ps := st.SearchPlayers(PlayerFilter{BrazilianOnly: true}); len(ps) != 2 {
		t.Fatalf("brazilian: %+v", ps)
	}
	if ps := st.SearchPlayers(PlayerFilter{Club: "Flamengo", Position: "ST"}); len(ps) != 1 {
		t.Fatalf("club+position: %+v", ps)
	}
}

func TestAsk(t *testing.T) {
	st := fixtureStore(t)
	for _, q := range []string{
		"Show me all Flamengo vs Palmeiras matches",
		"What matches did Palmeiras play in 2023?",
		"Who won the 2023 Brasileirão?",
		"What is Corinthians' home record in 2022?",
		"Find all Brazilian players in the dataset",
		"Who is Gabriel Barbosa?",
		"What's the average goals per match in the Brasileirão?",
		"Show me the biggest wins in the dataset",
		"Which players play for Flamengo?",
		"What competitions has Palmeiras played in?",
	} {
		ans := st.Ask(q)
		if ans == "" || len(ans) < 10 {
			t.Errorf("Ask(%q) = %q", q, ans)
		}
	}
	if ans := st.Ask("Who won the 2023 Brasileirão?"); ans[len(ans)-1] == 0 {
		t.Fatal("empty")
	}
}

func TestMCPProtocol(t *testing.T) {
	st := fixtureStore(t)
	init := st.handle(rpcRequest("initialize", map[string]interface{}{"protocolVersion": "2024-11-05"}))
	if init == nil || init.Result == nil {
		t.Fatal("initialize failed")
	}
	list := st.handle(rpcRequest("tools/list", nil))
	if list == nil {
		t.Fatal("tools/list failed")
	}
	call := st.handle(rpcRequest("tools/call", map[string]interface{}{"name": "team_stats", "arguments": map[string]interface{}{"team": "Flamengo", "season": float64(2023)}}))
	if call == nil || call.Error != nil {
		t.Fatalf("tools/call: %+v", call)
	}
	// Notification returns no response.
	if st.handle(rpcRequest("notifications/initialized", nil)) != nil {
		t.Fatal("notification should not produce a response")
	}
	if st.handle(rpcRequest("nope", nil)) == nil || st.handle(rpcRequest("nope", nil)).Error.Code != -32601 {
		t.Fatal("unknown method should be -32601")
	}
}

func rpcRequest(method string, params interface{}) RPCRequest {
	var raw []byte
	if params != nil {
		// encode via fmt-free helper: use json marshal in test file
		raw = mustJSON(params)
	}
	return RPCRequest{JSONRPC: "2.0", ID: float64(1), Method: method, Params: raw}
}
