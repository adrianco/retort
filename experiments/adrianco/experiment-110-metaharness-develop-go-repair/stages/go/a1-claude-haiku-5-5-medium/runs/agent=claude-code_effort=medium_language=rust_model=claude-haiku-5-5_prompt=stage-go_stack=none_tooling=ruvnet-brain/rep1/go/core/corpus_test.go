package core_test

// The golden corpus (ADR 4): every scenario's input.jsonl must produce exactly the
// expected.jsonl recorded from the Rust reference, field by field.
//
// The recorded files are git-ignored. Materialise them first with
//   cargo run --release -p plausibility-sim -- corpus update --write
// (run from the repository root). The test skips a scenario whose files are absent.

import (
	"bufio"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	core "plausibility/core"
)

const corpusRoot = "../../corpus"

type manifestRow struct {
	scenario        string
	inputRecords    int
	expectedRecords int
}

func readManifest(t *testing.T) []manifestRow {
	t.Helper()
	f, err := os.Open(filepath.Join(corpusRoot, "manifest.tsv"))
	if err != nil {
		t.Fatalf("manifest: %v", err)
	}
	defer f.Close()
	var rows []manifestRow
	sc := bufio.NewScanner(f)
	first := true
	for sc.Scan() {
		if first { // header
			first = false
			continue
		}
		cols := strings.Split(sc.Text(), "\t")
		if len(cols) < 8 {
			continue
		}
		in, _ := strconv.Atoi(cols[5])
		exp, _ := strconv.Atoi(cols[6])
		rows = append(rows, manifestRow{scenario: cols[0], inputRecords: in, expectedRecords: exp})
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	return rows
}

func loadRecords(t *testing.T, path string) []core.Record {
	t.Helper()
	f, err := os.Open(path)
	if err != nil {
		t.Fatalf("open %s: %v", path, err)
	}
	defer f.Close()
	var out []core.Record
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 1<<20), 1<<30)
	for sc.Scan() {
		if len(strings.TrimSpace(sc.Text())) == 0 {
			continue
		}
		r, err := core.ParseRecord(sc.Bytes())
		if err != nil {
			t.Fatalf("%s: %v", path, err)
		}
		out = append(out, r)
	}
	if err := sc.Err(); err != nil {
		t.Fatal(err)
	}
	return out
}

func TestGoldenCorpus(t *testing.T) {
	rows := readManifest(t)
	if len(rows) == 0 {
		t.Fatal("manifest has no rows")
	}
	ran := 0
	for _, row := range rows {
		row := row
		t.Run(row.scenario, func(t *testing.T) {
			dir := filepath.Join(corpusRoot, row.scenario)
			inPath := filepath.Join(dir, "input.jsonl")
			if _, err := os.Stat(inPath); err != nil {
				t.Skipf("corpus files not materialised (%v); run corpus update --write", err)
			}
			f, err := os.Open(inPath)
			if err != nil {
				t.Fatal(err)
			}
			defer f.Close()
			lines, err := core.ParseInput(f)
			if err != nil {
				t.Fatalf("parse input: %v", err)
			}
			var actual []core.Record
			if err := core.Replay(lines, func(r *core.Record) { actual = append(actual, *r) }); err != nil {
				t.Fatalf("replay: %v", err)
			}
			expected := loadRecords(t, filepath.Join(dir, "expected.jsonl"))
			if err := core.CompareRecords(expected, actual); err != nil {
				t.Fatal(err)
			}
			if len(actual) != row.expectedRecords {
				t.Fatalf("manifest says %d records, Go produced %d", row.expectedRecords, len(actual))
			}
			ran++
		})
	}
	if ran == 0 {
		t.Skip("no corpus files present; nothing compared")
	}
}
