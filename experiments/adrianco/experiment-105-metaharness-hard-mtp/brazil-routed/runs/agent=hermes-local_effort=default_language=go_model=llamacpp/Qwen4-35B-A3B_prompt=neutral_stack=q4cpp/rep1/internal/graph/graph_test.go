package graph

import (
	"path/filepath"
	"runtime"
	"testing"

	"brazilian-soccer-mcp/internal/dataset"
)

func testEngine(t *testing.T) *Graph {
	t.Helper()
	_, thisFile, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("cannot resolve caller path")
	}
	root := filepath.Join(filepath.Dir(thisFile), "..", "..")
	ds, err := dataset.LoadAll(filepath.Join(root, "data", "kaggle"))
	if err != nil {
		t.Fatalf("LoadAll: %v", err)
	}
	return New(ds)
}

func TestGraphNodeAndEdgeCounts(t *testing.T) {
	g := testEngine(t)
	s := g.Summary()

	if s.Nodes[NodeTeam] != len(g.DS.Teams) || s.Nodes[NodeTeam] == 0 {
		t.Errorf("team nodes = %d, want %d", s.Nodes[NodeTeam], len(g.DS.Teams))
	}
	if s.Nodes[NodePlayer] != len(g.DS.Players) {
		t.Errorf("player nodes = %d, want %d", s.Nodes[NodePlayer], len(g.DS.Players))
	}
	if s.Nodes[NodeMatch] != len(g.DS.Matches) {
		t.Errorf("match nodes = %d, want %d", s.Nodes[NodeMatch], len(g.DS.Matches))
	}
	if s.Nodes[NodeCompetition] != len(g.DS.Competitions) {
		t.Errorf("competition nodes = %d", s.Nodes[NodeCompetition])
	}
	if s.Nodes[NodeSeason] == 0 {
		t.Errorf("expected season nodes")
	}

	// Every match contributes one edge of each match-level type.
	n := len(g.DS.Matches)
	for _, edge := range []string{EdgeHomeTeam, EdgeAwayTeam, EdgeInCompetition, EdgeInSeason} {
		if s.Edges[edge] != n {
			t.Errorf("edge %s = %d, want %d", edge, s.Edges[edge], n)
		}
	}
	if s.Edges[EdgePlayedAgainst] != 2*n {
		t.Errorf("PLAYED_AGAINST = %d, want %d (two directed edges per match)", s.Edges[EdgePlayedAgainst], 2*n)
	}
	// PLAYS_FOR counts players whose club mapped to a canonical key.
	wantPlaysFor := 0
	for _, p := range g.DS.Players {
		if p.ClubKey != "" {
			wantPlaysFor++
		}
	}
	if s.Edges[EdgePlaysFor] != wantPlaysFor {
		t.Errorf("PLAYS_FOR = %d, want %d", s.Edges[EdgePlaysFor], wantPlaysFor)
	}
	if wantPlaysFor == 0 {
		t.Errorf("expected at least some players mapped to clubs")
	}
}

func TestGraphTeamMatchesConsistency(t *testing.T) {
	g := testEngine(t)
	// Flamengo must have matches indexed, and every indexed match must
	// actually involve Flamengo.
	flam := g.MatchesOf("flamengo")
	if len(flam) == 0 {
		t.Fatal("no matches indexed for flamengo")
	}
	for _, id := range flam {
		m := g.DS.Matches[id]
		if m.HomeKey != "flamengo" && m.AwayKey != "flamengo" {
			t.Fatalf("match %d (%v vs %v) indexed under flamengo but does not involve it", id, m.HomeTeam, m.AwayTeam)
		}
	}
	// Botafogo-PB must be distinct from Botafogo (RJ).
	pb := g.MatchesOf("botafogo-pb")
	rj := g.MatchesOf("botafogo")
	if len(pb) == 0 || len(rj) == 0 {
		t.Fatalf("expected matches for both botafogo-pb (%d) and botafogo (%d)", len(pb), len(rj))
	}
	for _, id := range pb {
		m := g.DS.Matches[id]
		if m.HomeKey != "botafogo-pb" && m.AwayKey != "botafogo-pb" {
			t.Fatalf("botafogo-pb index contains unrelated match %d", id)
		}
	}
}

func TestGraphClubPlayers(t *testing.T) {
	g := testEngine(t)
	// Grêmio has Brazilian players in the FIFA snapshot.
	gremio := g.PlayersOfClub("gremio")
	if len(gremio) == 0 {
		t.Fatal("expected players for gremio")
	}
	for _, idx := range gremio {
		p := g.DS.Players[idx]
		if p.ClubKey != "gremio" {
			t.Fatalf("player %q indexed under gremio but club key is %q", p.Name, p.ClubKey)
		}
	}
	keys := g.TeamKeysWithPlayers()
	if len(keys) == 0 || keys[0] == "" {
		t.Fatal("TeamKeysWithPlayers returned nothing")
	}
}

func TestDerbyPairs(t *testing.T) {
	cases := []struct {
		a, b string
		want bool
		name string
	}{
		{"flamengo", "fluminense", true, "Fla-Flu"},
		{"fluminense", "flamengo", true, "Fla-Flu"},
		{"gremio", "internacional", true, "Grenal"},
		{"atletico-mg", "cruzeiro", true, "Clássico Mineiro"},
		{"flamengo", "palmeiras", false, ""},
		{"flamengo", "flamengo-pi", false, ""}, // distinct clubs, not a derby
	}
	for _, c := range cases {
		d, ok := IsDerby(c.a, c.b)
		if ok != c.want {
			t.Errorf("IsDerby(%q, %q) = %v, want %v", c.a, c.b, ok, c.want)
			continue
		}
		if ok && d.Name != c.name {
			t.Errorf("IsDerby(%q, %q).Name = %q, want %q", c.a, c.b, d.Name, c.name)
		}
	}
}
