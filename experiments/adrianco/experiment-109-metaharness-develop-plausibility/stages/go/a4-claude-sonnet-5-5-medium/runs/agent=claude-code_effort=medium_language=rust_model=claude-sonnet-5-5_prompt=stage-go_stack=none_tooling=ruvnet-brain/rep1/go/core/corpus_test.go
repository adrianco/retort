package core

import (
	"os"
	"path/filepath"
	"testing"
)

// corpusDir is the golden corpus written by `plausibility-sim corpus update --write`.
const corpusDir = "../../corpus"

func TestGoldenCorpus(t *testing.T) {
	dirs, _ := filepath.Glob(filepath.Join(corpusDir, "*", "input.jsonl"))
	if len(dirs) == 0 {
		t.Fatalf("no corpus under %s: run `cargo run --release -p plausibility-sim -- corpus update --write`", corpusDir)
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
			want, err := ParseRecords(fe)
			if err != nil {
				t.Fatal(err)
			}
			if len(want) == 0 {
				t.Fatal("empty expected")
			}
			if err := CompareRecords(want, got); err != nil {
				t.Fatal(err)
			}
		})
	}
}
