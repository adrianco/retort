package plausibility_test

import (
	"bufio"
	"crypto/sha256"
	"encoding/hex"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	plausibility "plausibility/core"
	"plausibility/core/internal/stream"
)

// corpusRow is one line of corpus/manifest.tsv (SPEC.md section 9).
type corpusRow struct {
	scenario, scenarioSHA, inputSHA, expectedSHA string
	inputRecords, expectedRecords                int
}

// repoRoot is the repository root, two levels above this package (go/core).
const repoRoot = "../.."

func readManifest(t *testing.T) []corpusRow {
	t.Helper()
	path := filepath.Join(repoRoot, "corpus", "manifest.tsv")
	f, err := os.Open(path)
	if err != nil {
		t.Fatalf("%v; generate the corpus first with `cargo run --release -p plausibility-sim -- corpus update --write`", err)
	}
	defer f.Close()
	var rows []corpusRow
	sc := bufio.NewScanner(f)
	first := true
	for sc.Scan() {
		if first { // header
			first = false
			continue
		}
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		c := strings.Split(line, "\t")
		if len(c) != 8 {
			t.Fatalf("manifest row has %d columns: %q", len(c), line)
		}
		in, err1 := strconv.Atoi(c[5])
		ex, err2 := strconv.Atoi(c[6])
		if err1 != nil || err2 != nil {
			t.Fatalf("bad record counts in manifest row %q", line)
		}
		rows = append(rows, corpusRow{c[0], c[2], c[3], c[4], in, ex})
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	return rows
}

func sha256File(t *testing.T, path string) string {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("reading corpus file: %v", err)
	}
	sum := sha256.Sum256(b)
	return hex.EncodeToString(sum[:])
}

// TestGoldenCorpus checks the golden corpus: every scenario's recorded input, run through the Go hot
// path, must reproduce the recorded expected output field by field (ADR 4).
func TestGoldenCorpus(t *testing.T) {
	rows := readManifest(t)
	if len(rows) == 0 {
		t.Fatal("manifest has no rows")
	}
	for _, row := range rows {
		row := row
		t.Run(row.scenario, func(t *testing.T) {
			// The files must still be the ones the manifest records.
			if got := sha256File(t, filepath.Join(repoRoot, "scenarios", row.scenario+".toml")); got != row.scenarioSHA {
				t.Fatalf("scenario file hash %s, manifest %s", got, row.scenarioSHA)
			}
			dir := filepath.Join(repoRoot, "corpus", row.scenario)
			inPath := filepath.Join(dir, "input.jsonl")
			exPath := filepath.Join(dir, "expected.jsonl")
			if got := sha256File(t, inPath); got != row.inputSHA {
				t.Fatalf("input hash %s, manifest %s", got, row.inputSHA)
			}
			if got := sha256File(t, exPath); got != row.expectedSHA {
				t.Fatalf("expected hash %s, manifest %s", got, row.expectedSHA)
			}

			inF, err := os.Open(inPath)
			if err != nil {
				t.Fatal(err)
			}
			defer inF.Close()
			inputs, err := stream.ReadInput(inF)
			if err != nil {
				t.Fatal(err)
			}
			if len(inputs) != row.inputRecords {
				t.Fatalf("input lines %d, manifest %d", len(inputs), row.inputRecords)
			}

			exF, err := os.Open(exPath)
			if err != nil {
				t.Fatal(err)
			}
			defer exF.Close()
			expected, err := stream.ParseRecords(exF)
			if err != nil {
				t.Fatal(err)
			}
			if len(expected) != row.expectedRecords {
				t.Fatalf("expected records %d, manifest %d", len(expected), row.expectedRecords)
			}

			actual, err := stream.Run(inputs)
			if err != nil {
				t.Fatal(err)
			}
			if err := stream.CompareRecords(expected, actual); err != nil {
				t.Fatal(err)
			}
		})
	}
}

// TestGoldenCorpusCoversEveryHazard checks that the corpus exercises every hot-path
// hazard and every rung, so the golden comparison is not vacuous.
func TestGoldenCorpusCoversEveryHazard(t *testing.T) {
	var seenFlags uint16
	var seenRungs [4]bool
	var seenKinds [4]bool
	for _, row := range readManifest(t) {
		exF, err := os.Open(filepath.Join(repoRoot, "corpus", row.scenario, "expected.jsonl"))
		if err != nil {
			t.Fatal(err)
		}
		recs, err := stream.ParseRecords(exF)
		exF.Close()
		if err != nil {
			t.Fatal(err)
		}
		for _, r := range recs {
			seenFlags |= r.Verdict.Flags
			seenRungs[r.Verdict.Rung] = true
			seenKinds[r.Kind] = true
		}
	}
	hot := plausibility.FlagMissing | plausibility.FlagOverflow | plausibility.FlagCorrupted |
		plausibility.FlagOutOfOrder | plausibility.FlagTooRapid | plausibility.FlagInfrequent | plausibility.FlagDelayed
	if seenFlags&hot != hot {
		t.Errorf("hot hazards not all present in corpus: have %#x, want %#x", seenFlags&hot, hot)
	}
	for r, ok := range seenRungs {
		if !ok {
			t.Errorf("rung %d never reached in corpus", r)
		}
	}
	for k, ok := range seenKinds {
		if !ok {
			t.Errorf("record kind %d never produced in corpus", k)
		}
	}
}
