package main

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"
	"time"
)

func TestSoccer(t *testing.T) {
	g, e := load("data/kaggle")
	if e != nil {
		t.Fatal(e)
	}
	run := func(t *testing.T, tool string, q Query) Obj {
		t.Helper()
		start := time.Now()
		r, e := q.run(g, tool)
		if e != nil {
			t.Fatal(e)
		}
		budget := 5 * time.Second
		if tool == "matches" || tool == "players" {
			budget = 2 * time.Second
		}
		if time.Since(start) > budget {
			t.Error("query exceeded budget")
		}
		return r
	}
	t.Run("Given the six files each source is independently searchable", func(t *testing.T) {
		for i, n := range []int{4180, 6886, 1337, 1255, 10296} {
			if r := run(t, "matches", Query{Source: files[i]}); r["fixtures"] != n {
				t.Error(files[i], r["fixtures"])
			}
		}
		if len(g.Players) != 18207 {
			t.Fatal(len(g.Players))
		}
	})
	t.Run("When asking for Fla-Flu both directions have dates scores and competition", func(t *testing.T) {
		r := run(t, "matches", Query{Team: "Flamengo - RJ", Opponent: "Fluminense", Competition: "Serie A", Season: 2019, Derby: true})
		ms := r["matches"].(Obj)["items"].([]*Match)
		if len(ms) != 2 || ms[0].homeKey == ms[1].homeKey {
			t.Fatal(ms)
		}
		for _, m := range ms {
			if m.Date == "" || !m.played() || m.Competition != league || len(m.Sources) != 3 {
				t.Fatal(m)
			}
		}
		if r["records"].(Obj)["total"] != 2 {
			t.Fatal(r)
		}
	})
	t.Run("When calculating 2019 standings Flamengo earns 90 points without duplicates", func(t *testing.T) {
		r := run(t, "standings", Query{Season: 2019, Competition: "Brasileirao"})
		top := r["records"].(Obj)["items"].([]*Record)[0]
		if r["played"] != 380 || key(top.Team) != "flamengo" || top.Points != 90 || top.Wins != 28 || top.Draws != 6 || top.Losses != 4 || top.GoalsFor != 86 || top.GoalsAgainst != 37 || r["goalsPerMatch"] != 2.31 {
			t.Fatal(top)
		}
	})
	t.Run("When requesting Palmeiras in 2023 records balance", func(t *testing.T) {
		r := run(t, "statistics", Query{Team: "Sociedade Esportiva Palmeiras", Season: 2023, Competition: league})
		a := r["records"].(Obj)["items"].([]*Record)[0]
		if a.Matches != 37 || a.Wins+a.Draws+a.Losses != 37 || a.GoalsFor <= a.GoalsAgainst {
			t.Fatal(a)
		}
	})
	t.Run("Home records and extended results fill missing scores", func(t *testing.T) {
		r := run(t, "statistics", Query{Team: "Sport Club Corinthians Paulista", Venue: "home", Competition: league, Season: 2022})
		if r["played"] != 19 {
			t.Fatal(r)
		}
	})
	t.Run("Cup finals include extended data and support inclusive dates", func(t *testing.T) {
		r := run(t, "matches", Query{From: "24/09/2023", To: "2023-09-24", Home: "São Paulo FC", Away: "Flamengo", Stage: "final", Competition: cup})
		if r["draws"] != 1 {
			t.Fatal(r)
		}
	})
	t.Run("When joining Gremio to FIFA the roster and fixtures are present", func(t *testing.T) {
		r := run(t, "team_profile", Query{Team: "Gremio-RS", Season: 2019})
		if r["played"].(int) < 38 || r["fifaSnapshot"].(Obj)["total"].(int) == 0 {
			t.Fatal(r)
		}
	})
	t.Run("Brazilian player lookup includes skill ratings", func(t *testing.T) {
		r := run(t, "players", Query{Nationality: "Brazil", Details: true, Limit: 1})
		p := r["items"].([]Row)[0]
		if p["Name"] != "Neymar Jr" || p["Dribbling"] == "" {
			t.Fatal(p)
		}
	})
	t.Run("Grouped trends and margins", func(t *testing.T) {
		r := run(t, "statistics", Query{Group: "season", Competition: league})
		if r["groupHomeRecords"].(map[string]*Record)["2020"].Matches != 380 {
			t.Fatal(r)
		}
		m := run(t, "matches", Query{Sort: "margin", Played: true})["matches"].(Obj)["items"].([]*Match)[0]
		if *m.HomeGoal-*m.AwayGoal < 7 && *m.AwayGoal-*m.HomeGoal < 7 {
			t.Fatal(m)
		}
	})
	t.Run("MCP handshake discovery and tool invocation", func(t *testing.T) {
		in := strings.NewReader(`{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"players","arguments":{"name":"Neymar Jr"}}}
{"jsonrpc":"2.0","id":4,"method":"bad"}
`)
		var buf bytes.Buffer
		if e := serve(g, in, &buf); e != nil {
			t.Fatal(e)
		}
		lines := strings.Split(strings.TrimSpace(buf.String()), "\n")
		if len(lines) != 4 {
			t.Fatal(len(lines))
		}
		for i, s := range []string{"2025-03-26", "inputSchema", "Neymar Jr", "-32601"} {
			if !json.Valid([]byte(lines[i])) || !strings.Contains(lines[i], s) {
				t.Fatal(lines[i])
			}
		}
	})
}

func TestInvalidArguments(t *testing.T) {
	for _, args := range []string{`{"venue":"sideways"}`, `{"club":"abc"}`, `{"limit":"many"}`, `null`} {
		r := handle(&Graph{}, []byte(`{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"matches","arguments":`+args+`}}`))
		if r["error"] == nil {
			t.Fatal(args)
		}
	}
}
