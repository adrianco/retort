package main

import (
	"os"
	"path/filepath"
	"testing"
)

// writeFakeDataset creates a directory holding minimally-valid copies of all
// six dataset files (header + one row each) so resolveDataDir can be tested
// without the real data.
func writeFakeDataset(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	files := map[string]string{
		"Brasileirao_Matches.csv":        "datetime,home_team,home_team_state,away_team,away_team_state,home_goal,away_goal,season,round\n",
		"novo_campeonato_brasileiro.csv": "ID,Data,Ano\n",
		"Brazilian_Cup_Matches.csv":      "round,datetime,home_team,away_team\n",
		"Libertadores_Matches.csv":       "datetime,home_team,away_team\n",
		"BR-Football-Dataset.csv":        "tournament,home,away\n",
		"fifa_data.csv":                  "ID,Name\n",
	}
	for name, content := range files {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	return dir
}

func TestResolveDataDirExplicitFlag(t *testing.T) {
	dir := writeFakeDataset(t)
	got, err := resolveDataDir(dir)
	if err != nil {
		t.Fatalf("resolveDataDir(%q): %v", dir, err)
	}
	abs, _ := filepath.Abs(dir)
	if got != abs {
		t.Errorf("resolveDataDir = %q, want %q", got, abs)
	}
}

func TestResolveDataDirMissing(t *testing.T) {
	if _, err := resolveDataDir(filepath.Join(t.TempDir(), "nope")); err == nil {
		t.Error("expected error for a directory without the datasets")
	}
	// A directory with only some files must also fail.
	partial := t.TempDir()
	if err := os.WriteFile(filepath.Join(partial, "fifa_data.csv"), []byte("ID,Name\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := resolveDataDir(partial); err == nil {
		t.Error("expected error for an incomplete dataset directory")
	}
}

func TestResolveDataDirWalkUp(t *testing.T) {
	// When the flag is empty, resolveDataDir walks up from the working
	// directory looking for data/kaggle. Run from a temp tree that mimics
	// the repo layout.
	root := t.TempDir()
	dataDir := filepath.Join(root, "data", "kaggle")
	if err := os.MkdirAll(dataDir, 0o755); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{
		"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv",
		"Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
		"BR-Football-Dataset.csv", "fifa_data.csv",
	} {
		if err := os.WriteFile(filepath.Join(dataDir, name), []byte("x\n"), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	sub := filepath.Join(root, "cmd", "deep")
	if err := os.MkdirAll(sub, 0o755); err != nil {
		t.Fatal(err)
	}
	origWD, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Chdir(sub); err != nil {
		t.Fatal(err)
	}
	defer os.Chdir(origWD) //nolint:errcheck

	got, err := resolveDataDir("")
	if err != nil {
		t.Fatalf("walk-up resolution failed: %v", err)
	}
	if !samePath(got, dataDir) {
		t.Errorf("resolveDataDir = %q, want %q", got, dataDir)
	}
}

func samePath(a, b string) bool {
	ab, err1 := filepath.EvalSymlinks(a)
	bb, err2 := filepath.EvalSymlinks(b)
	return err1 == nil && err2 == nil && ab == bb
}
