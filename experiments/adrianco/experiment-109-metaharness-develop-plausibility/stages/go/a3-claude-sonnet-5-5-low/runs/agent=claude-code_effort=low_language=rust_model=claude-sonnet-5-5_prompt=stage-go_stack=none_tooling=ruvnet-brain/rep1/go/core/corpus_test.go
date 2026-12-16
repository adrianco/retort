package core

import (
	"bufio"
	"os"
	"path/filepath"
	"testing"
)

// corpusDir is the repository's golden corpus (ADR 4), shared with the Rust core.
const corpusDir = "../../corpus"

func TestGoldenCorpus(t *testing.T) {
	dirs, _ := filepath.Glob(filepath.Join(corpusDir, "*", "input.jsonl"))
	if len(dirs) == 0 {
		t.Fatalf("golden corpus not materialised: run `cargo run --release -p plausibility-sim -- corpus update --write`")
	}
	for _, in := range dirs {
		dir := filepath.Dir(in)
		t.Run(filepath.Base(dir), func(t *testing.T) {
			fi, err := os.Open(in)
			if err != nil {
				t.Fatal(err)
			}
			defer fi.Close()
			got, err := RunStream(fi)
			if err != nil {
				t.Fatal(err)
			}
			fe, err := os.Open(filepath.Join(dir, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			defer fe.Close()
			sc := bufio.NewScanner(fe)
			sc.Buffer(make([]byte, 1<<20), 1<<26)
			n := 0
			for sc.Scan() {
				want, err := ParseRecord(sc.Bytes())
				if err != nil {
					t.Fatalf("expected line %d: %v", n+1, err)
				}
				if n >= len(got) {
					t.Fatalf("Go produced %d records, expected more", len(got))
				}
				if d := RecordDiff(&want, &got[n]); d != "" {
					t.Fatalf("record %d differs in %s\nwant %s\n got %s", n, d, RecordJSON(&want), RecordJSON(&got[n]))
				}
				n++
			}
			if n != len(got) {
				t.Fatalf("expected %d records, Go produced %d", n, len(got))
			}
			t.Logf("%d records identical", n)
		})
	}
}
