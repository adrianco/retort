package store

import (
	"strings"
	"testing"
)

func TestPlayerQueries_SearchByName(t *testing.T) {
	st := mustStore(t)

	// "Find Neymar's player data." (FIFA lists him as "Neymar Jr".)
	players, total := st.SearchPlayers(PlayerFilter{Name: "Neymar", Limit: 20})
	if total == 0 {
		t.Fatalf("no players for 'Neymar'")
	}
	var neymar *Player
	for i := range players {
		if players[i].Name == "Neymar Jr" {
			neymar = &players[i]
		}
	}
	if neymar == nil {
		t.Fatalf("'Neymar Jr' not among results: %v", playerNames(players))
	}
	// Oracle: Neymar, overall 92, LW, Paris Saint-Germain, Brazilian.
	if neymar.Overall != 92 || neymar.Position != "LW" || neymar.Club != "Paris Saint-Germain" {
		t.Errorf("Neymar = overall %d pos %s club %s, want 92/LW/Paris Saint-Germain",
			neymar.Overall, neymar.Position, neymar.Club)
	}
	if neymar.Nationality != "Brazil" {
		t.Errorf("Neymar nationality = %q, want Brazil", neymar.Nationality)
	}
}

func TestPlayerQueries_BraziliansOnly(t *testing.T) {
	st := mustStore(t)

	// Oracle: 827 Brazilians in the FIFA dataset.
	_, total := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 1})
	if total != 827 {
		t.Errorf("Brazilian players = %d, want 827", total)
	}
	// "Brazilian" must also resolve.
	_, total2 := st.SearchPlayers(PlayerFilter{Nationality: "Brazilian", Limit: 1})
	if total2 != 827 {
		t.Errorf("'Brazilian' players = %d, want 827", total2)
	}

	// All results are Brazilian.
	players, _ := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Limit: 100})
	for _, p := range players {
		if !strings.EqualFold(p.Nationality, "Brazil") {
			t.Errorf("non-Brazilian player in results: %s (%s)", p.Name, p.Nationality)
		}
	}
}

func TestPlayerQueries_SearchGabriel(t *testing.T) {
	st := mustStore(t)

	// "Which Brazilian players start with Gabriel?"
	players, total := st.SearchPlayers(PlayerFilter{Name: "Gabriel", Nationality: "Brazil", Limit: 50})
	if total != 11 {
		t.Errorf("Gabriel* Brazilians = %d, want 11", total)
	}
	names := map[string]int{}
	for _, p := range players {
		names[p.Name] = p.Overall
	}
	// Oracle includes Gabriel Jesus (83), Gabriel Paulista (82), Gabriel Boschilia (76).
	for _, want := range []struct {
		name string
		ovr  int
	}{
		{"Gabriel Jesus", 83},
		{"Gabriel Paulista", 82},
		{"Gabriel Boschilia", 76},
	} {
		ovr, ok := names[want.name]
		if !ok {
			t.Errorf("%s missing from results: %v", want.name, names)
		} else if ovr != want.ovr {
			t.Errorf("%s overall = %d, want %d", want.name, ovr, want.ovr)
		}
	}
}

func TestPlayerQueries_TopByOverall(t *testing.T) {
	st := mustStore(t)

	// "Top Brazilian players by overall rating."
	players, _ := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Sort: "overall", Limit: 5})
	if len(players) != 5 {
		t.Fatalf("got %d players", len(players))
	}
	// Oracle: Neymar Jr 92 on top.
	if players[0].Name != "Neymar Jr" || players[0].Overall != 92 {
		t.Errorf("top player = %s (%d), want Neymar Jr (92)", players[0].Name, players[0].Overall)
	}
	// Descending order.
	for i := 1; i < len(players); i++ {
		if players[i-1].Overall < players[i].Overall {
			t.Fatalf("not sorted descending at %d", i)
		}
	}
}

func TestPlayerQueries_PositionFilter(t *testing.T) {
	st := mustStore(t)

	// Position group filter: Brazilian forwards. Oracle: 152.
	players, total := st.SearchPlayers(PlayerFilter{PositionGroup: "forward", Nationality: "Brazil", Limit: 500})
	if total != 152 {
		t.Errorf("Brazilian forwards = %d, want 152", total)
	}
	for _, p := range players {
		if !positionInGroup(p.Position, "forward") {
			t.Errorf("%s (%s) is not a forward", p.Name, p.Position)
		}
	}
	// Plural group name must work too.
	_, totalPlural := st.SearchPlayers(PlayerFilter{PositionGroup: "forwards", Nationality: "Brazil", Limit: 1})
	if totalPlural != 152 {
		t.Errorf("'forwards' = %d, want 152", totalPlural)
	}

	// Exact position: Brazilian goalkeepers. Oracle: 68.
	gks, total := st.SearchPlayers(PlayerFilter{Position: "GK", Nationality: "Brazil", Limit: 1})
	if total != 68 {
		t.Errorf("Brazilian GKs = %d, want 68", total)
	}
	if len(gks) > 0 && gks[0].Position != "GK" {
		t.Errorf("first GK = %s", gks[0].Position)
	}
}

func TestPlayerQueries_Sorting(t *testing.T) {
	st := mustStore(t)

	// Potential: descending.
	players, _ := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Sort: "potential", Limit: 20})
	for i := 1; i < len(players); i++ {
		if players[i-1].Potential < players[i].Potential {
			t.Fatalf("potential sort not descending at %d: %d then %d", i, players[i-1].Potential, players[i].Potential)
		}
	}

	// Age: ascending.
	players, _ = st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Sort: "age", Limit: 20})
	for i := 1; i < len(players); i++ {
		if players[i-1].Age > players[i].Age {
			t.Fatalf("age sort not ascending at %d: %d then %d", i, players[i-1].Age, players[i].Age)
		}
	}

	// Name: alphabetical (accent-folded).
	players, _ = st.SearchPlayers(PlayerFilter{Nationality: "Brazil", Sort: "name", Limit: 20})
	for i := 1; i < len(players); i++ {
		if foldLower(players[i-1].Name) > foldLower(players[i].Name) {
			t.Fatalf("name sort not alphabetical at %d: %q then %q", i, players[i-1].Name, players[i].Name)
		}
	}
}

func TestPlayerQueries_MinOverall(t *testing.T) {
	st := mustStore(t)

	// Oracle: Brazilians rated 90+: Neymar Jr only (92).
	players, total := st.SearchPlayers(PlayerFilter{Nationality: "Brazil", MinOverall: 90, Limit: 10})
	if total != 1 {
		t.Errorf("Brazilians >= 90 = %d, want 1", total)
	}
	if total == 1 && players[0].Name != "Neymar Jr" {
		t.Errorf("top Brazilian = %s, want Neymar Jr", players[0].Name)
	}
}

// Feature: Player-Team Relationship
//
// Scenario: Find players by team (Gherkin from the spec)
//   Given the player dataset is loaded
//   When I search for players of "Santos"
//   Then I should receive a list of players with their details

func TestPlayerQueries_ClubPlayers(t *testing.T) {
	st := mustStore(t)

	// Club matching is a case/accent-insensitive substring ("Club containing").
	// Oracle: 46 players whose club contains "santos" — 20 in "Santos" and
	// 26 in "Santos Laguna" (the Mexican club also matches).
	players, total := st.SearchPlayers(PlayerFilter{Club: "Santos", Limit: 100})
	if total != 46 {
		t.Errorf("players with club containing 'Santos' = %d, want 46", total)
	}
	exact := 0
	for _, p := range players {
		if !strings.Contains(strings.ToLower(p.Club), "santos") {
			t.Errorf("club %q does not contain 'santos'", p.Club)
		}
		if p.Club == "Santos" {
			exact++
		}
	}
	if exact != 20 {
		t.Errorf("players at club exactly 'Santos' = %d, want 20", exact)
	}
}

func TestPlayerQueries_ClubSummary(t *testing.T) {
	st := mustStore(t)

	// "What players does Santos FC have?"
	sum, err := st.ClubPlayersSummary("Santos")
	if err != nil {
		t.Fatalf("ClubPlayersSummary: %v", err)
	}
	if sum["total_players"].(int) != 46 {
		t.Errorf("total = %v, want 46 (Santos + Santos Laguna)", sum["total_players"])
	}
	if sum["brazilian_players"].(int) != 21 {
		t.Errorf("brazilians = %v, want 21", sum["brazilian_players"])
	}

	// The two matched clubs are reported separately.
	clubs := map[string]int{}
	for _, entry := range sum["club_names"].([]map[string]any) {
		clubs[entry["club"].(string)] = entry["players"].(int)
	}
	if clubs["Santos"] != 20 || clubs["Santos Laguna"] != 26 {
		t.Errorf("club breakdown = %v, want Santos 20 / Santos Laguna 26", clubs)
	}

	// Position groups across both clubs.
	groups := sum["position_groups"].(map[string]int)
	if groups["forward"] != 7 || groups["midfielder"] != 16 || groups["defender"] != 14 || groups["goalkeeper"] != 5 {
		t.Errorf("position groups = %v, want 7/16/14/5", groups)
	}

	// Top player: Luimo Boas Santos (79) of Santos.
	top := sum["top_players"].([]Player)
	if len(top) == 0 || top[0].Name != "Luimo Boas Santos" || top[0].Overall != 79 {
		t.Errorf("top player = %+v, want Luimo Boas Santos 79", top[0])
	}
}

func TestPlayerQueries_ClubNotFound(t *testing.T) {
	st := mustStore(t)

	// Flamengo and Palmeiras are absent from the FIFA dataset. The query must
	// succeed with 0 players and an explanatory note (never an error, never
	// invented players).
	for _, club := range []string{"Flamengo", "Palmeiras"} {
		sum, err := st.ClubPlayersSummary(club)
		if err != nil {
			t.Fatalf("ClubPlayersSummary(%s): %v", club, err)
		}
		if sum["total_players"].(int) != 0 {
			t.Errorf("%s players = %v, want 0", club, sum["total_players"])
		}
		note, _ := sum["note"].(string)
		if !strings.Contains(note, club) {
			t.Errorf("%s: expected explanatory note mentioning the club, got %q", club, note)
		}
	}
}

func TestPlayerQueries_PositionGroups(t *testing.T) {
	// Unit-level checks of the position taxonomy.
	fwd, ok := PositionsForGroup("forward")
	if !ok || len(fwd) == 0 {
		t.Fatalf("forward group missing")
	}
	if !positionInGroup("ST", "forward") || !positionInGroup("LW", "forward") || !positionInGroup("CF", "forward") {
		t.Errorf("forward group incomplete")
	}
	if positionInGroup("CB", "forward") || positionInGroup("GK", "forward") {
		t.Errorf("forward group too broad")
	}
	if !positionInGroup("CM", "midfielder") || !positionInGroup("CDM", "midfielder") || !positionInGroup("CAM", "midfielder") {
		t.Errorf("midfield group incomplete")
	}
	if !positionInGroup("CB", "defender") || !positionInGroup("LWB", "defender") || !positionInGroup("RCB", "defender") {
		t.Errorf("defender group incomplete")
	}
	if !positionInGroup("GK", "goalkeeper") || positionInGroup("GK", "defender") {
		t.Errorf("goalkeeper group wrong")
	}
	// Case-insensitive and plural-tolerant.
	if !positionInGroup("st", "Forwards") {
		t.Errorf("'Forwards' should include ST")
	}
	if _, ok := PositionsForGroup("winger"); ok {
		t.Errorf("unknown group should not resolve")
	}
}

func TestPlayerQueries_TeamOverview(t *testing.T) {
	st := mustStore(t)

	// Palmeiras: rich match data, no FIFA players.
	overview, err := st.TeamOverview("Palmeiras", 2019)
	if err != nil {
		t.Fatalf("TeamOverview: %v", err)
	}
	fifa := overview["fifa_players"].(map[string]any)
	if fifa["total_players"].(int) != 0 {
		t.Errorf("Palmeiras FIFA players = %v, want 0", fifa["total_players"])
	}
	// record_all_competitions is a Record for all competitions.
	rec, ok := overview["record_all_competitions"].(Record)
	if !ok || rec.Matches == 0 {
		t.Errorf("expected match record, got %T %v", overview["record_all_competitions"], overview["record_all_competitions"])
	}
	// By-competition breakdown must include the Brasileirão datasets.
	byComp, ok := overview["record_by_competition"].(map[string]Record)
	if !ok {
		t.Fatalf("record_by_competition has type %T", overview["record_by_competition"])
	}
	if byComp[CompBrasileirao].Matches < 700 {
		t.Errorf("Palmeiras Brasileirão matches = %d, want >= 700", byComp[CompBrasileirao].Matches)
	}
	// record_season is the all-competitions record for 2019; it must agree
	// with a direct TeamStats call for the same filter.
	direct, err := st.TeamStats(TeamStatsQuery{Team: "Palmeiras", Season: 2019})
	if err != nil {
		t.Fatalf("TeamStats: %v", err)
	}
	seasonRec, ok := overview["record_season"].(Record)
	if !ok || seasonRec != direct.Record {
		t.Errorf("record_season = %v, want %+v", overview["record_season"], direct.Record)
	}
	if seasonRec.Matches < 100 {
		t.Errorf("Palmeiras 2019 all-competition matches = %d, want >= 100", seasonRec.Matches)
	}
}

func TestPlayerQueries_TeamOverviewStateSuffix(t *testing.T) {
	st := mustStore(t)

	// "Flamengo-RJ" must resolve to FIFA club "Flamengo" for the player
	// section (and find no players, since FIFA lacks Flamengo).
	overview, err := st.TeamOverview("Flamengo-RJ", 0)
	if err != nil {
		t.Fatalf("TeamOverview: %v", err)
	}
	team := overview["team"].(map[string]any)
	if team["key"] != "flamengo" || team["qualifier"] != "RJ" {
		t.Errorf("team key/qualifier = %v/%v, want flamengo/RJ", team["key"], team["qualifier"])
	}
	fifa := overview["fifa_players"].(map[string]any)
	if fifa["total_players"].(int) != 0 {
		t.Errorf("Flamengo-RJ FIFA players = %v, want 0", fifa["total_players"])
	}
}

func playerNames(ps []Player) []string {
	out := make([]string, 0, len(ps))
	for _, p := range ps {
		out = append(out, p.Name)
	}
	return out
}
