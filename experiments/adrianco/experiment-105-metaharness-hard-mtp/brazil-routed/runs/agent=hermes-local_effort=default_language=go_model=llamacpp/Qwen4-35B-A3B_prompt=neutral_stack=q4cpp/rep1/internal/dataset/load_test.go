package dataset

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"
)

// dataDir resolves the repository's data/kaggle directory from a test file
// deep inside the module tree.
func dataDir(t *testing.T) string {
	t.Helper()
	_, thisFile, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("cannot resolve caller path")
	}
	// .../internal/dataset/load_test.go -> repo root
	root := filepath.Join(filepath.Dir(thisFile), "..", "..")
	dir := filepath.Join(root, "data", "kaggle")
	if _, err := os.Stat(dir); err != nil {
		t.Fatalf("data directory %s not found: %v", dir, err)
	}
	return dir
}

func TestLoadAllLoadsEveryFile(t *testing.T) {
	ds, err := LoadAll(dataDir(t))
	if err != nil {
		t.Fatalf("LoadAll failed: %v", err)
	}

	// Every provided file must appear in the reports with rows read.
	byPath := map[string]FileReport{}
	for _, r := range ds.Reports {
		byPath[r.Path] = r
	}
	expectedFiles := []string{
		"Brasileirao_Matches.csv",
		"novo_campeonato_brasileiro.csv",
		"Brazilian_Cup_Matches.csv",
		"Libertadores_Matches.csv",
		"BR-Football-Dataset.csv",
		"fifa_data.csv",
	}
	for _, f := range expectedFiles {
		r, ok := byPath[f]
		if !ok {
			t.Errorf("file %s was not loaded", f)
			continue
		}
		if r.RowsRead == 0 {
			t.Errorf("file %s reported 0 rows read", f)
		}
		if r.RowsKept == 0 {
			t.Errorf("file %s kept 0 rows", f)
		}
		t.Logf("%s: read=%d kept=%d skipped=%d warnings=%v", r.Path, r.RowsRead, r.RowsKept, r.RowsSkipped, r.Warnings)
	}

	// Row counts close to the specification (allow small tolerance for
	// skipped junk rows).
	counts := map[string]int{
		"Brasileirao_Matches.csv":        4180,
		"novo_campeonato_brasileiro.csv": 6886,
		"Brazilian_Cup_Matches.csv":      1337,
		"Libertadores_Matches.csv":       1255,
		"BR-Football-Dataset.csv":        10296,
		"fifa_data.csv":                  18207,
	}
	for f, want := range counts {
		r := byPath[f]
		if r.RowsRead < want-10 || r.RowsRead > want+10 {
			t.Errorf("%s: rows read %d, expected about %d", f, r.RowsRead, want)
		}
	}

	// Players loaded.
	if len(ds.Players) < 18000 {
		t.Errorf("loaded %d players, expected about 18207", len(ds.Players))
	}

	// Matches: raw total minus deduplicated duplicates minus rows skipped
	// during loading (unparseable goals, self-match artifacts, ...).
	rawTotal := 4180 + 6886 + 1337 + 1255 + 10296
	totalSkipped := 0
	for _, r := range ds.Reports {
		totalSkipped += r.RowsSkipped
	}
	if len(ds.Matches)+ds.DedupRemoved()+totalSkipped != rawTotal {
		t.Errorf("matches %d + dedup removed %d + skipped %d != raw total %d",
			len(ds.Matches), ds.DedupRemoved(), totalSkipped, rawTotal)
	}
	t.Logf("matches after dedup: %d (removed %d duplicates, skipped %d artifact/junk rows, %d of them self-matches)",
		len(ds.Matches), ds.DedupRemoved(), totalSkipped, ds.SelfMatchesSkipped())

	// Deduplication must actually have happened for the two double-recorded
	// competitions (Brasileirão 2012-2019 and Copa do Brasil 2014-2021 overlap).
	if ds.DedupRemoved() == 0 {
		t.Errorf("expected some duplicate fixtures to be merged, got 0")
	}

	// Every match has canonical team keys.
	for _, m := range ds.Matches {
		if m.HomeKey == "" || m.AwayKey == "" {
			t.Fatalf("match %d has empty team key: %+v", m.ID, m)
		}
		if m.HomeKey == m.AwayKey {
			t.Errorf("match %d has identical home/away team %q", m.ID, m.HomeKey)
		}
	}

	// Competitions present.
	for _, comp := range []string{CompBrasileirao, CompCopaBrasil, CompLibertadores, CompSerieA, CompSerieB, CompSerieC} {
		if _, ok := ds.Competitions[comp]; !ok {
			t.Errorf("competition %s missing from dataset", comp)
		}
	}

	// Brasileirão spans 2003-2022 across its two sources.
	bra := ds.Competitions[CompBrasileirao]
	if bra == nil || len(bra.Seasons) == 0 {
		t.Fatal("brasileirao competition info missing")
	}
	if bra.Seasons[0] != 2003 || bra.Seasons[len(bra.Seasons)-1] != 2022 {
		t.Errorf("brasileirao seasons = %d..%d, want 2003..2022", bra.Seasons[0], bra.Seasons[len(bra.Seasons)-1])
	}
	if len(bra.Sources) != 2 {
		t.Errorf("brasileirao sources = %v, want 2 files", bra.Sources)
	}

	// The 2019 Brasileirão must have ~380 unique fixtures after dedup
	// (both files record the same season; duplicates merged).
	n2019 := ds.MatchCountByCompetitionSeason(CompBrasileirao, 2019)
	if n2019 < 370 || n2019 > 420 {
		t.Errorf("2019 brasileirao matches = %d, expected about 380 after dedup", n2019)
	}
	t.Logf("2019 brasileirao fixtures after dedup: %d", n2019)

	// Brazilian players exist and map to canonical clubs.
	br := 0
	withClub := 0
	for _, p := range ds.Players {
		if p.Nationality == "Brazil" {
			br++
			if p.ClubKey != "" {
				withClub++
			}
		}
	}
	if br < 800 {
		t.Errorf("only %d Brazilian players", br)
	}
	t.Logf("Brazilian players: %d (%d with canonical club keys)", br, withClub)

	// Canonical team index sanity.
	if len(ds.Teams) < 30 {
		t.Errorf("only %d canonical teams", len(ds.Teams))
	}
	for _, key := range []string{"flamengo", "palmeiras", "sao-paulo", "corinthians", "gremio", "vasco", "sport", "america-mg", "atletico-mg", "athletico-pr"} {
		if _, ok := ds.Teams[key]; !ok {
			t.Errorf("expected canonical team %q in index", key)
		}
	}
	// Distinct-club sanity: Botafogo-PB and Botafogo (RJ) must not merge.
	if _, ok := ds.Teams["botafogo-pb"]; !ok {
		t.Errorf("expected distinct team botafogo-pb")
	}
	if _, ok := ds.Teams["botafogo"]; !ok {
		t.Errorf("expected team botafogo (RJ)")
	}
}

func TestLoadAllFailsOnMissingFile(t *testing.T) {
	_, err := LoadAll(filepath.Join(t.TempDir(), "nonexistent"))
	if err == nil {
		t.Fatal("expected error loading from missing directory")
	}
}

func TestParseCSVLines(t *testing.T) {
	text := "a,b,c\n1,2,3\n\"x,y\",z,\"q\"\"q\"\n"
	rows, err := parseCSVLines(text)
	if err != nil {
		t.Fatalf("parseCSVLines: %v", err)
	}
	if len(rows) != 3 {
		t.Fatalf("got %d rows, want 3: %v", len(rows), rows)
	}
	if rows[1][0] != "1" || rows[2][0] != "x,y" || rows[2][2] != `q"q` {
		t.Errorf("unexpected parse result: %v", rows)
	}
	// CRLF tolerance.
	rows, err = parseCSVLines("a,b\r\n1,2\r\n")
	if err != nil || len(rows) != 2 || rows[1][1] != "2" {
		t.Errorf("CRLF parse failed: %v %v", rows, err)
	}
}
