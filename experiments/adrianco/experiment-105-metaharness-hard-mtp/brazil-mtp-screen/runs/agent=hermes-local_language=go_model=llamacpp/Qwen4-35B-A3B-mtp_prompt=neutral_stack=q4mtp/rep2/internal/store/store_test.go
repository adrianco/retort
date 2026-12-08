package store

import (
	"os"
	"path/filepath"
	"testing"
)

// dataDir walks up from the test's working directory (the package dir) to
// find the repository's data/kaggle directory, skipping the test when the
// datasets are not present (e.g. when the package is distributed alone).
func dataDir(t *testing.T) string {
	t.Helper()
	dir, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	for i := 0; i < 10; i++ {
		candidate := filepath.Join(dir, "data", "kaggle")
		if fi, err := os.Stat(filepath.Join(candidate, "Brasileirao_Matches.csv")); err == nil && !fi.IsDir() {
			return candidate
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	t.Skip("data/kaggle datasets not found; skipping integration test")
	return ""
}

func loadStore(t *testing.T) *Store {
	t.Helper()
	st, err := NewStore(dataDir(t))
	if err != nil {
		t.Fatalf("NewStore: %v", err)
	}
	return st
}

func TestLoadAllFiles(t *testing.T) {
	st := loadStore(t)

	wantFiles := []struct {
		file                 string
		rows, kept, impaired int
	}{
		{"Brasileirao_Matches.csv", 4180, 4180, 82},
		{"novo_campeonato_brasileiro.csv", 6886, 6886, 0},
		{"Brazilian_Cup_Matches.csv", 1337, 1337, 16},
		{"Libertadores_Matches.csv", 1255, 1255, 2},
		{"BR-Football-Dataset.csv", 10296, 10296, 0},
		{"fifa_data.csv", 18207, 18207, 0},
	}
	if len(st.Files) != len(wantFiles) {
		t.Fatalf("loaded %d file stats, want %d", len(st.Files), len(wantFiles))
	}
	for i, w := range wantFiles {
		got := st.Files[i]
		if got.File != w.file || got.Rows != w.rows || got.Kept != w.kept || got.Impaired != w.impaired {
			t.Errorf("file %d: %+v, want %s rows=%d kept=%d impaired=%d",
				i, got, w.file, w.rows, w.kept, w.impaired)
		}
	}

	matchRows := 4180 + 6886 + 1337 + 1255 + 10296
	if len(st.Matches) != matchRows {
		t.Errorf("loaded %d matches, want %d", len(st.Matches), matchRows)
	}
	if len(st.Players) != 18207 {
		t.Errorf("loaded %d players, want 18207", len(st.Players))
	}
}

// TestPerSourceCountsAndIntegrity guards against slice-index corruption:
// every source must hold exactly its file's row count, the first match must
// be the first data row of the first file, and no two matches may be exact
// duplicates. (Regression: buildMatch once returned a zero ID and the BRFB
// loader overwrote Matches[0] with every row.)
func TestPerSourceCountsAndIntegrity(t *testing.T) {
	st := loadStore(t)

	bySrc := map[string]int{}
	for i := range st.Matches {
		bySrc[st.Matches[i].Source]++
	}
	wantSrc := map[string]int{
		"Brasileirao_Matches.csv":        4180,
		"novo_campeonato_brasileiro.csv": 6886,
		"Brazilian_Cup_Matches.csv":      1337,
		"Libertadores_Matches.csv":       1255,
		"BR-Football-Dataset.csv":        10296,
	}
	for src, want := range wantSrc {
		if bySrc[src] != want {
			t.Errorf("source %s: %d matches, want %d", src, bySrc[src], want)
		}
	}

	m0 := st.Matches[0]
	if m0.Source != "Brasileirao_Matches.csv" || m0.HomeTeam != "Palmeiras-SP" || m0.AwayTeam != "Portuguesa-SP" {
		t.Errorf("Matches[0] = %+v, want Palmeiras-SP vs Portuguesa-SP from Brasileirao_Matches.csv", m0)
	}

	seen := map[string]bool{}
	dups := 0
	for i := range st.Matches {
		m := &st.Matches[i]
		k := m.Source + "|" + m.HomeTeam + "|" + m.AwayTeam + "|" + m.Date.Format("2006-01-02")
		if seen[k] {
			dups++
		}
		seen[k] = true
	}
	if dups != 0 {
		t.Errorf("found %d exact duplicate matches", dups)
	}

	// Every BR-Football match must carry its extended statistics.
	withStats := 0
	for i := range st.Matches {
		if st.Matches[i].Source == "BR-Football-Dataset.csv" {
			if st.Matches[i].Stats == nil {
				t.Fatalf("BRFB match %d (%s vs %s) has no Stats", i,
					st.Matches[i].HomeTeam, st.Matches[i].AwayTeam)
			}
			withStats++
		}
	}
	if withStats != 10296 {
		t.Errorf("%d BRFB matches with Stats, want 10296", withStats)
	}
}

// TestImpairedRows verifies the "NA"/"-" score rows are kept but flagged.
func TestImpairedRows(t *testing.T) {
	st := loadStore(t)

	invalid := map[string]int{}
	for i := range st.Matches {
		m := &st.Matches[i]
		if !m.GoalsValid {
			invalid[m.Source]++
		}
	}
	wantInvalid := map[string]int{
		"Brasileirao_Matches.csv":   82,
		"Brazilian_Cup_Matches.csv": 16,
		"Libertadores_Matches.csv":  2,
	}
	for src, want := range wantInvalid {
		if invalid[src] != want {
			t.Errorf("%s: %d matches with invalid scores, want %d", src, invalid[src], want)
		}
	}
	for _, src := range []string{"novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv"} {
		if invalid[src] != 0 {
			t.Errorf("%s: unexpected %d matches with invalid scores", src, invalid[src])
		}
	}

	// The corrupt Libertadores row (season "NA", goals "-") must be present
	// with a note and no season.
	found := false
	for i := range st.Matches {
		m := &st.Matches[i]
		if m.Source == "Libertadores_Matches.csv" && m.Season == 0 {
			found = true
			if m.Note == "" {
				t.Errorf("corrupt Libertadores match has no explanatory note: %+v", m)
			}
		}
	}
	if !found {
		t.Error("corrupt Libertadores row (season NA) not found in store")
	}
}

func TestSeasonsAndCompetitions(t *testing.T) {
	st := loadStore(t)

	seasons := st.SortedSeasons()
	if len(seasons) == 0 || seasons[0] != 2003 || seasons[len(seasons)-1] != 2023 {
		t.Errorf("season range = %v..%v, want 2003..2023", seasons[0], seasons[len(seasons)-1])
	}

	bras := st.SeasonsForComp(CompBrasileirao)
	if len(bras) == 0 || bras[0] != 2003 || bras[len(bras)-1] != 2023 {
		t.Errorf("brasileirao seasons = %v..%v, want 2003..2023", bras[0], bras[len(bras)-1])
	}
	// The two Brasileirão files cover overlapping seasons independently.
	if len(st.MatchesFor(CompBrasileirao, 2019, "Brasileirao_Matches.csv")) != 380 {
		t.Errorf("2019 Brasileirao_Matches.csv should hold 380 matches")
	}
	if len(st.MatchesFor(CompBrasileirao, 2019, "novo_campeonato_brasileiro.csv")) != 380 {
		t.Errorf("2019 novo_campeonato_brasileiro.csv should hold 380 matches")
	}

	libertadores := st.SeasonsForComp(CompLibertadores)
	if len(libertadores) == 0 || libertadores[0] != 2013 || libertadores[len(libertadores)-1] != 2022 {
		t.Errorf("libertadores seasons = %v..%v, want 2013..2022", libertadores[0], libertadores[len(libertadores)-1])
	}
}

func TestTeamIndexCrossFileIdentity(t *testing.T) {
	st := loadStore(t)

	// Atlético-MG must be one canonical team across the files that spell it
	// differently: "Atletico-MG" (bras), "Atlético-MG" (novo),
	// "Atletico Mineiro" (BRFB), "Atlético Mineiro - MG" (cup).
	ids := st.MatchesForKey("atletico mineiro")
	if len(ids) == 0 {
		t.Fatal("no matches indexed under 'atletico mineiro'")
	}
	srcs := map[string]bool{}
	for _, id := range ids {
		srcs[st.Matches[id].Source] = true
	}
	for _, src := range []string{"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv"} {
		if !srcs[src] {
			t.Errorf("Atlético-MG identity missing source %s (have %v)", src, srcs)
		}
	}
	// ... but a match indexed under both keys must be a genuine head-to-head
	// between the two clubs (one side each), never a single-club mix-up.
	goIDs := st.MatchesForKey("atletico goianiense")
	if len(goIDs) == 0 {
		t.Fatal("no matches indexed under 'atletico goianiense'")
	}
	inGo := map[int]bool{}
	for _, id := range goIDs {
		inGo[id] = true
	}
	shared := 0
	for _, id := range ids {
		if !inGo[id] {
			continue
		}
		shared++
		m := &st.Matches[id]
		h, a := m.HomeBase, m.AwayBase
		if !((h == "atletico mineiro" && a == "atletico goianiense") ||
			(h == "atletico goianiense" && a == "atletico mineiro")) {
			t.Errorf("match %d indexed under both Atlético keys but is not their head-to-head: %s vs %s (bases %s/%s)",
				id, m.HomeTeam, m.AwayTeam, h, a)
		}
	}
	if shared == 0 {
		t.Log("note: no Atlético-MG vs Atlético-GO fixtures in the data")
	}

	// Flamengo is indexed under its bare key in every file.
	if len(st.MatchesForKey("flamengo")) == 0 {
		t.Error("no matches indexed under 'flamengo'")
	}
}

func TestPlayersIndexes(t *testing.T) {
	st := loadStore(t)

	brazilians := st.PlayersByNationality("brazil")
	if len(brazilians) != 827 {
		t.Errorf("%d Brazilian players, want 827", len(brazilians))
	}

	gremio := 0
	for i := range st.Players {
		if st.Players[i].ClubKey == "gremio" {
			gremio++
		}
	}
	if gremio != 20 {
		t.Errorf("%d Grêmio players, want 20", gremio)
	}

	// Neymar must be present with the documented attributes.
	found := false
	for i := range st.Players {
		p := &st.Players[i]
		if p.Name == "Neymar Jr" {
			found = true
			if p.Overall != 92 || p.Position != "LW" || p.Nationality != "Brazil" {
				t.Errorf("Neymar Jr = overall %d pos %s nat %s, want 92 LW Brazil", p.Overall, p.Position, p.Nationality)
			}
			if p.PosGroup != "Forward" {
				t.Errorf("Neymar position group = %q, want Forward", p.PosGroup)
			}
		}
	}
	if !found {
		t.Error("Neymar Jr not found in player data")
	}
}

func TestTeamDirectory(t *testing.T) {
	st := loadStore(t)

	dir := st.TeamDirectory()
	if len(dir) == 0 {
		t.Fatal("empty team directory")
	}
	// Most-appearing teams first.
	if dir[0].Matches < dir[len(dir)-1].Matches {
		t.Error("team directory not sorted by appearances")
	}
	// Atlético-MG must be a single directory entry (promotion merges the
	// spellings), not one entry per raw spelling.
	mg := 0
	for _, ti := range dir {
		if ti.Base == "atletico mineiro" {
			mg++
		}
	}
	if mg != 1 {
		t.Errorf("%d directory entries for atletico mineiro, want exactly 1", mg)
	}
	if ti := st.TeamInfo("atletico mineiro"); ti == nil || ti.DisplayName == "" {
		t.Errorf("TeamInfo(atletico mineiro) missing or display-less: %+v", ti)
	}
}

func TestNewStoreMissingDir(t *testing.T) {
	if _, err := NewStore(filepath.Join(t.TempDir(), "nope")); err == nil {
		t.Error("NewStore on a missing directory should fail")
	}
}
