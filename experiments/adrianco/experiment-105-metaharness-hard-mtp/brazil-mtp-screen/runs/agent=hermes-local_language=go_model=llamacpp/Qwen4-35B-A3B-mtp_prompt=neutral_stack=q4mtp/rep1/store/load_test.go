package store

import (
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
)

// testStore is loaded once per test binary from the repository's
// data/kaggle directory (found by walking up from the package directory).
var (
	testStoreOnce sync.Once
	testStore     *Store
	testStoreErr  error
)

func mustStore(t *testing.T) *Store {
	t.Helper()
	testStoreOnce.Do(func() {
		dir := findDataDir(t)
		testStore, testStoreErr = Load(dir)
	})
	if testStoreErr != nil {
		t.Fatalf("loading datasets: %v", testStoreErr)
	}
	return testStore
}

func findDataDir(t *testing.T) string {
	t.Helper()
	dir, err := os.Getwd()
	if err != nil {
		t.Fatalf("getwd: %v", err)
	}
	for {
		candidate := filepath.Join(dir, "data", "kaggle")
		if fi, err := os.Stat(candidate); err == nil && fi.IsDir() {
			return candidate
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			t.Fatalf("data/kaggle not found above %s", dir)
		}
		dir = parent
	}
}

// Feature: Data loading
// All six CSV files must load, with correct row counts, UTF-8 preserved
// and placeholder scores handled.

func TestLoad_AllSixFilesLoadable(t *testing.T) {
	// Given the repository datasets are present
	st := mustStore(t)

	// Then every dataset loaded with the expected row counts
	want := map[string]int{
		DatasetBrasileirao:  4180,
		DatasetCopaDoBrasil: 1337,
		DatasetLibertadores: 1255,
		DatasetBRFootball:   10296,
		DatasetHistorico:    6886,
	}
	if len(st.Datasets) != 6 {
		t.Fatalf("expected 6 datasets, got %d", len(st.Datasets))
	}
	seen := map[string]int{}
	for _, d := range st.Datasets {
		seen[d.ID] = d.Matches
		if d.SkippedRows != 0 {
			t.Errorf("dataset %s: %d rows skipped during load", d.ID, d.SkippedRows)
		}
	}
	for id, n := range want {
		if seen[id] != n {
			t.Errorf("dataset %s: loaded %d matches, want %d", id, seen[id], n)
		}
	}
	if len(st.Players) != 18207 {
		t.Errorf("loaded %d players, want 18207", len(st.Players))
	}
	if len(st.Matches) != 23954 {
		t.Errorf("loaded %d matches total, want 23954", len(st.Matches))
	}
}

func TestLoad_UTF8Preserved(t *testing.T) {
	st := mustStore(t)

	// Given Brazilian Portuguese text with accents and cedillas
	found := map[string]bool{
		"Criciúma":  false, // cedilla + accent (Copa do Brasil source)
		"Grêmio":    false, // accent (Brasileirão source uses "Gremio")
		"São Paulo": false,
		"Náutico":   false,
	}
	for _, m := range st.Matches {
		for name := range found {
			if strings.Contains(m.HomeTeam, name) || strings.Contains(m.AwayTeam, name) {
				found[name] = true
			}
		}
	}
	for name, ok := range found {
		if !ok {
			t.Errorf("UTF-8 team name %q not found in loaded data", name)
		}
	}

	// And normalized lookups fold the accents: "Criciúma - SC" matches "criciuma"
	ref := NormalizeTeam("Criciúma - SC")
	if ref.Base != "criciuma" || ref.Qual != "SC" {
		t.Errorf("NormalizeTeam(Criciúma - SC) = %v, want {criciuma SC}", ref)
	}
	count := 0
	for i := range st.Matches {
		m := &st.Matches[i]
		if NormalizeTeam("Criciúma").Matches(m.Home) || NormalizeTeam("Criciúma").Matches(m.Away) {
			count++
		}
	}
	if count == 0 {
		t.Errorf("no matches found for normalized 'Criciúma'")
	}
}

func TestLoad_PlaceholderScores(t *testing.T) {
	st := mustStore(t)

	// Given matches recorded as "NA"/"-" (scheduled but never played or
	// recorded): 82 in Brasileirao_Matches, 16 in Brazilian_Cup_Matches,
	// 2 in Libertadores_Matches.
	na := 0
	for i := range st.Matches {
		m := &st.Matches[i]
		if m.HomeGoals == nil || m.AwayGoals == nil {
			na++
		}
	}
	if na != 100 {
		t.Errorf("expected 100 matches without scores, got %d", na)
	}

	// And the known Chapecoense 2016 round 38 fixture is present with null scores
	found := false
	for i := range st.Matches {
		m := &st.Matches[i]
		if m.Dataset == DatasetBrasileirao && m.Season == 2016 && m.Round == "38" &&
			m.Home.Base == "chapecoense" && m.Away.Base == "atletico" && m.HomeGoals == nil {
			found = true
			break
		}
	}
	if !found {
		t.Errorf("Chapecoense 2016 round 38 NA-score match not loaded correctly")
	}

	// And the fully-NA Libertadores row keeps season 0 and empty date
	for i := range st.Matches {
		m := &st.Matches[i]
		if m.Dataset == DatasetLibertadores && m.Date == "" && m.Season == 0 {
			if m.Home.Base != "flamengo" || m.Away.Base != "atletico" {
				t.Errorf("unexpected undated match: %s vs %s", m.HomeTeam, m.AwayTeam)
			}
		}
	}
}

func TestLoad_MissingFileFails(t *testing.T) {
	// Given a directory without the datasets
	dir := t.TempDir()

	// Then Load fails with a helpful error
	_, err := Load(dir)
	if err == nil {
		t.Fatal("Load on empty directory should fail")
	}
	for _, f := range []string{"Brasileirao_Matches.csv", "fifa_data.csv"} {
		if !strings.Contains(err.Error(), f) {
			t.Errorf("error %q should mention missing file %s", err.Error(), f)
		}
	}
}

func TestLoad_DisplayNames(t *testing.T) {
	st := mustStore(t)

	// The most informative raw name wins for a normalized key
	if got := st.DisplayName(TeamRef{"palmeiras", "SP"}); got != "Palmeiras-SP" {
		t.Errorf("DisplayName(palmeiras/SP) = %q, want %q", got, "Palmeiras-SP")
	}
	if got := st.DisplayName(TeamRef{"gremio", "RS"}); got != "Gremio-RS" {
		t.Errorf("DisplayName(gremio/RS) = %q, want %q", got, "Gremio-RS")
	}
}

func TestLoad_SeveralRowsPerDataset(t *testing.T) {
	st := mustStore(t)
	// Sanity: each dataset's seasons match the documented coverage.
	expectSeasons := map[string][2]int{
		DatasetBrasileirao:  {2012, 2022},
		DatasetCopaDoBrasil: {2012, 2021},
		DatasetLibertadores: {2013, 2022},
		DatasetBRFootball:   {2014, 2023},
		DatasetHistorico:    {2003, 2019},
	}
	for _, d := range st.Datasets {
		want, ok := expectSeasons[d.ID]
		if !ok || len(d.Seasons) == 0 {
			continue
		}
		if d.Seasons[0] != want[0] || d.Seasons[len(d.Seasons)-1] != want[1] {
			t.Errorf("dataset %s seasons %v, want %d..%d", d.ID, d.Seasons, want[0], want[1])
		}
	}
}
