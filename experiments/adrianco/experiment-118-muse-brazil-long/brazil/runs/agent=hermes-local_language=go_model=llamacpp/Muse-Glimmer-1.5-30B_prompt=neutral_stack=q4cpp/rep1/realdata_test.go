package main

import (
	"encoding/json"
	"testing"
)

func mustJSON(v interface{}) []byte {
	b, err := json.Marshal(v)
	if err != nil {
		panic(err)
	}
	return b
}

// TestRealData loads the bundled Kaggle data when present (skipped in CI
// without data/) and verifies coverage claimed by TASK.md.
func TestRealData(t *testing.T) {
	st, err := LoadStore("data/kaggle")
	if err != nil {
		t.Skipf("real data unavailable: %v", err)
	}
	if len(st.Matches) < 20000 {
		t.Fatalf("expected ~23k matches, got %d", len(st.Matches))
	}
	if len(st.Players) < 10000 {
		t.Fatalf("expected ~18k players, got %d", len(st.Players))
	}
	for f, want := range map[string]int{
		"Brasileirao_Matches.csv": 4180, "Brazilian_Cup_Matches.csv": 1337,
		"Libertadores_Matches.csv": 1254, // one undated "NA" row is skipped
		"BR-Football-Dataset.csv":  10296, "novo_campeonato_brasileiro.csv": 6886, "fifa_data.csv": 18207,
	} {
		if st.FileCounts[f] != want {
			t.Errorf("%s: got %d want %d", f, st.FileCounts[f], want)
		}
	}
	// Cross-file: Brazilian players and a Flamengo H2H.
	if len(st.SearchPlayers(PlayerFilter{BrazilianOnly: true})) == 0 {
		t.Fatal("no Brazilian players")
	}
	if h := st.HeadToHead("Flamengo", "Fluminense", "", 0, 0); h.Total == 0 {
		t.Fatal("no Flamengo-Fluminense matches")
	}
	if rows := st.Standings("Brasileirão", 2019); len(rows) == 0 {
		t.Fatal("no 2019 Brasileirão standings")
	}
	if ans := st.Ask("Who won the 2019 Brasileirão?"); ans == "" {
		t.Fatal("ask won returned empty")
	}
}
