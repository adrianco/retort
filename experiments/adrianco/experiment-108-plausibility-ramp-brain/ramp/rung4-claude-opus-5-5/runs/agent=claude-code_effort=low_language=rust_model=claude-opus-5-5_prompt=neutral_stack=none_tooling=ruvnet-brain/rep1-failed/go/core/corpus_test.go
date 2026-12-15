package core

import (
	"bufio"
	"bytes"
	"os"
	"os/exec"
	"path/filepath"
	"testing"
)

// corpusDir returns the generated golden corpus, generating it with the
// Rust simulator if needed (ADR 4: the corpus is regenerated, not stored).
func corpusDir(t *testing.T) string {
	if d := os.Getenv("PLAUSIBILITY_CORPUS"); d != "" {
		return d
	}
	root, _ := filepath.Abs("../..")
	dir := filepath.Join(root, "target", "corpus")
	if _, err := os.Stat(filepath.Join(dir, "fuzz-1", "expected.jsonl")); err != nil {
		cmd := exec.Command("cargo", "run", "-q", "-p", "plausibility-sim", "--", "corpus", "--out", dir)
		cmd.Dir = root
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("generating corpus: %v\n%s", err, out)
		}
	}
	return dir
}

func TestGoldenCorpus(t *testing.T) {
	dir := corpusDir(t)
	entries, err := os.ReadDir(dir)
	if err != nil {
		t.Fatal(err)
	}
	n := 0
	for _, e := range entries {
		if !e.IsDir() {
			continue
		}
		name := e.Name()
		t.Run(name, func(t *testing.T) {
			in, err := os.Open(filepath.Join(dir, name, "input.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			defer in.Close()
			exp, err := os.ReadFile(filepath.Join(dir, name, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			sc := bufio.NewScanner(bytes.NewReader(exp))
			sc.Buffer(make([]byte, 1<<20), 1<<24)
			i := 0
			err = RunStream(in, func(r *Record) {
				i++
				if !sc.Scan() {
					t.Fatalf("extra record %d: %s", i, MarshalRecord(r))
				}
				want, perr := ParseRecord(sc.Bytes())
				if perr != nil {
					t.Fatal(perr)
				}
				if !RecordsEqual(r, &want) {
					t.Fatalf("record %d differs\n got  %s\n want %s", i, MarshalRecord(r), sc.Bytes())
				}
				// Go's own JSON must parse back to the same record.
				back, perr := ParseRecord(MarshalRecord(r))
				if perr != nil || !RecordsEqual(r, &back) {
					t.Fatalf("record %d does not round-trip", i)
				}
			})
			if err != nil {
				t.Fatal(err)
			}
			if sc.Scan() {
				t.Fatalf("missing records after %d", i)
			}
			t.Logf("%s: %d records identical", name, i)
		})
		n++
	}
	if n < 11 {
		t.Fatalf("corpus has only %d scenarios", n)
	}
}
