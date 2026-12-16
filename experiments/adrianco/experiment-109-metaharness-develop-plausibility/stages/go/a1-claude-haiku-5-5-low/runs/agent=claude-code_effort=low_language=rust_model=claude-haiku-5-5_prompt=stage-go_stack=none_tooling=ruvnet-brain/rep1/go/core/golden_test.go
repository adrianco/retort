package core

import (
	"bufio"
	"crypto/sha256"
	"encoding/hex"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

// corpusDir is the golden corpus, written by `plausibility-sim corpus update --write`
// (SPEC.md section 9). The Go core must reproduce every expected.jsonl exactly.
const corpusDir = "../../corpus"

type manifestRow struct {
	scenario, inputSHA, expectedSHA string
	inputRecords, expectedRecords   int
}

func readManifest(t *testing.T) []manifestRow {
	t.Helper()
	f, err := os.Open(filepath.Join(corpusDir, "manifest.tsv"))
	if err != nil {
		t.Fatalf("golden corpus manifest: %v (run: cargo run --release -p plausibility-sim -- corpus update --write)", err)
	}
	defer f.Close()
	var rows []manifestRow
	sc := bufio.NewScanner(f)
	first := true
	for sc.Scan() {
		if first {
			first = false
			continue
		}
		c := strings.Split(sc.Text(), "\t")
		if len(c) != 8 {
			t.Fatalf("manifest row has %d columns: %q", len(c), sc.Text())
		}
		in, _ := strconv.Atoi(c[5])
		exp, _ := strconv.Atoi(c[6])
		rows = append(rows, manifestRow{c[0], c[3], c[4], in, exp})
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	return rows
}

func fileSHA(t *testing.T, path string) string {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("%v (run: cargo run --release -p plausibility-sim -- corpus update --write)", err)
	}
	h := sha256.Sum256(b)
	return hex.EncodeToString(h[:])
}

func TestGoldenCorpus(t *testing.T) {
	rows := readManifest(t)
	if len(rows) == 0 {
		t.Fatal("manifest has no rows")
	}
	for _, row := range rows {
		row := row
		t.Run(row.scenario, func(t *testing.T) {
			dir := filepath.Join(corpusDir, row.scenario)
			inPath := filepath.Join(dir, "input.jsonl")
			expPath := filepath.Join(dir, "expected.jsonl")
			if got := fileSHA(t, inPath); got != row.inputSHA {
				t.Fatalf("input.jsonl hash %s, manifest says %s", got, row.inputSHA)
			}
			if got := fileSHA(t, expPath); got != row.expectedSHA {
				t.Fatalf("expected.jsonl hash %s, manifest says %s", got, row.expectedSHA)
			}

			fin, err := os.Open(inPath)
			if err != nil {
				t.Fatal(err)
			}
			defer fin.Close()
			lines, err := ReadInput(fin)
			if err != nil {
				t.Fatal(err)
			}
			if len(lines) != row.inputRecords {
				t.Fatalf("input has %d lines, manifest says %d", len(lines), row.inputRecords)
			}
			fexp, err := os.Open(expPath)
			if err != nil {
				t.Fatal(err)
			}
			defer fexp.Close()
			expected, err := ReadRecords(fexp)
			if err != nil {
				t.Fatal(err)
			}
			if len(expected) != row.expectedRecords {
				t.Fatalf("expected has %d records, manifest says %d", len(expected), row.expectedRecords)
			}
			actual, err := RunStream(lines)
			if err != nil {
				t.Fatal(err)
			}
			if err := CompareRecords(expected, actual); err != nil {
				t.Fatal(err)
			}
		})
	}
}

// Ensure the scenario list in the test matches the corpus (no silent skips).
func TestGoldenCorpusCoversEveryScenario(t *testing.T) {
	rows := readManifest(t)
	entries, err := filepath.Glob(filepath.Join("..", "..", "scenarios", "*.toml"))
	if err != nil {
		t.Fatal(err)
	}
	if len(entries) != len(rows) {
		t.Fatalf("%d scenarios but %d manifest rows", len(entries), len(rows))
	}
}
