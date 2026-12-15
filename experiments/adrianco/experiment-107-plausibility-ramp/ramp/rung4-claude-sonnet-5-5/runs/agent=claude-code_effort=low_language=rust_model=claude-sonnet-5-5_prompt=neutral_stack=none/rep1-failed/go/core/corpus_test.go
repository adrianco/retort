package core

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestGoldenCorpus runs every corpus/<name>/input.jsonl and compares with
// expected.jsonl. PL_CORPUS points at the corpus directory (scripts/corpus.sh).
func TestGoldenCorpus(t *testing.T) {
	dir := os.Getenv("PL_CORPUS")
	if dir == "" {
		dir = "../../corpus"
	}
	inputs, _ := filepath.Glob(filepath.Join(dir, "*", "input.jsonl"))
	if len(inputs) == 0 {
		t.Skip("no corpus generated; run scripts/corpus.sh verify")
	}
	for _, in := range inputs {
		name := filepath.Base(filepath.Dir(in))
		t.Run(name, func(t *testing.T) {
			f, err := os.Open(in)
			if err != nil {
				t.Fatal(err)
			}
			defer f.Close()
			got, err := RunStream(f)
			if err != nil {
				t.Fatal(err)
			}
			raw, err := os.ReadFile(filepath.Join(filepath.Dir(in), "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			want := strings.Split(strings.TrimSpace(string(raw)), "\n")
			if len(got) != len(want) {
				t.Fatalf("records: got %d want %d", len(got), len(want))
			}
			for i := range want {
				if d := CompareLines(want[i], got[i]); d != "" {
					t.Fatalf("record %d: %s\nwant %s\n got %s", i+1, d, want[i], got[i])
				}
			}
		})
	}
}
