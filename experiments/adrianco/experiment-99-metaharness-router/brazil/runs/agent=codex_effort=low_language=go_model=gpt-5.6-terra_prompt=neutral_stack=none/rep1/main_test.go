package main

import (
	"path/filepath"
	"testing"
	"time"
)

func TestNormalization(t *testing.T) {
	if !teamMatch("São Paulo-SP", "sao paulo") {
		t.Fatal("accent and suffix should match")
	}
	if teamMatch("Flamengo", "Palmeiras") {
		t.Fatal("different teams matched")
	}
}
func TestDatabaseQueries(t *testing.T) {
	db, e := LoadDatabase(".")
	if e != nil {
		t.Fatal(e)
	}
	if len(db.Matches) < 20000 || len(db.Players) < 18000 {
		t.Fatalf("incomplete load: %d matches, %d players", len(db.Matches), len(db.Players))
	}
	ms := db.SearchMatches(MatchFilter{Team: "Palmeiras", Season: 2023, Limit: 5})
	if len(ms) == 0 {
		t.Fatal("expected Palmeiras matches")
	}
	for _, m := range ms {
		if m.Season != 2023 || (!teamMatch(m.Home, "Palmeiras") && !teamMatch(m.Away, "Palmeiras")) {
			t.Fatalf("bad match: %+v", m)
		}
	}
	ps := db.SearchPlayers("", "Brazil", "", "", 3)
	if len(ps) != 3 {
		t.Fatalf("got %d players", len(ps))
	}
	if db.TeamStats("Palmeiras", MatchFilter{Season: 2023}, false).Matches == 0 {
		t.Fatal("expected team stats")
	}
	if len(db.Standings("Brasileirao", 2019)) == 0 {
		t.Fatal("expected standings")
	}
}
func TestDateRange(t *testing.T) {
	db, e := LoadDatabase(".")
	if e != nil {
		t.Fatal(e)
	}
	from := time.Date(2023, 1, 1, 0, 0, 0, 0, time.UTC)
	to := time.Date(2023, 12, 31, 0, 0, 0, 0, time.UTC)
	for _, m := range db.SearchMatches(MatchFilter{Team: "Flamengo", From: from, To: to}) {
		if m.Date.Before(from) || m.Date.After(to.Add(24*time.Hour)) {
			t.Fatal("date filter failed")
		}
	}
	_ = filepath.Separator
}
