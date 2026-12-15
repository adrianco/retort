package jsonl

import (
	"os"
	"path/filepath"
	"testing"
)

// TestGoldenCorpus runs the Go hot path over every corpus scenario and
// requires exactly the expected records. Generate the corpus first:
//
//	cargo run -p plausibility-sim -- corpus update
func TestGoldenCorpus(t *testing.T) {
	dirs, _ := filepath.Glob("../../corpus/*/input.jsonl")
	if len(dirs) == 0 {
		t.Skip("corpus not generated; run `cargo run -p plausibility-sim -- corpus update`")
	}
	for _, in := range dirs {
		dir := filepath.Dir(in)
		t.Run(filepath.Base(dir), func(t *testing.T) {
			f, _ := os.Open(in)
			defer f.Close()
			got, err := RunStream(f)
			if err != nil {
				t.Fatal(err)
			}
			ef, _ := os.Open(filepath.Join(dir, "expected.jsonl"))
			defer ef.Close()
			want, err := ParseRecords(ef)
			if err != nil {
				t.Fatal(err)
			}
			if len(got) != len(want) {
				t.Fatalf("records %d want %d", len(got), len(want))
			}
			for i := range got {
				if !Equal(&got[i], &want[i]) {
					t.Fatalf("record %d differs:\n got %+v\nwant %+v", i, got[i], want[i])
				}
			}
		})
	}
}
