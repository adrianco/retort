package core

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// repoRoot is the repository root (two levels above go/core).
func repoRoot(t testing.TB) string {
	root, err := filepath.Abs(filepath.Join("..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(root, "corpus", "manifest.tsv")); err != nil {
		t.Fatalf("corpus/manifest.tsv not found under %s", root)
	}
	return root
}

type manifestRow struct {
	scenario, inputSHA, expectedSHA, producer string
}

func readManifest(t testing.TB, root string) []manifestRow {
	b, err := os.ReadFile(filepath.Join(root, "corpus", "manifest.tsv"))
	if err != nil {
		t.Fatal(err)
	}
	var rows []manifestRow
	for i, l := range strings.Split(strings.TrimSpace(string(b)), "\n") {
		if i == 0 || strings.TrimSpace(l) == "" {
			continue
		}
		f := strings.Split(l, "\t")
		if len(f) != 8 {
			t.Fatalf("bad manifest row %q", l)
		}
		rows = append(rows, manifestRow{scenario: f[0], inputSHA: f[3], expectedSHA: f[4], producer: f[7]})
	}
	if len(rows) == 0 {
		t.Fatal("empty manifest")
	}
	return rows
}

// materialise regenerates corpus/<scenario>/ with the Rust simulator if the recorded
// files are absent (they are not committed, ADR 4). The manifest must not change.
func materialise(t testing.TB, root string, rows []manifestRow) {
	missing := false
	for _, r := range rows {
		for _, f := range []string{"input.jsonl", "expected.jsonl"} {
			if _, err := os.Stat(filepath.Join(root, "corpus", r.scenario, f)); err != nil {
				missing = true
			}
		}
	}
	if !missing {
		return
	}
	before, _ := os.ReadFile(filepath.Join(root, "corpus", "manifest.tsv"))
	t.Logf("corpus files missing; running `plausibility-sim corpus update --write`")
	cmd := exec.Command("cargo", "run", "--quiet", "--release", "-p", "plausibility-sim", "--", "corpus", "update", "--write")
	cmd.Dir = root
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("materialising corpus: %v\n%s", err, out)
	}
	after, _ := os.ReadFile(filepath.Join(root, "corpus", "manifest.tsv"))
	if !bytes.Equal(before, after) {
		_ = os.WriteFile(filepath.Join(root, "corpus", "manifest.tsv"), before, 0o644)
		t.Fatal("regenerating the corpus changed manifest.tsv: the Rust side no longer matches the committed corpus")
	}
}

func sha(b []byte) string {
	h := sha256.Sum256(b)
	return hex.EncodeToString(h[:])
}

// TestGoldenCorpus runs the Go hot path over every recorded input of the golden
// corpus and compares its records field by field with expected.jsonl (ADR 4, SPEC.md 9).
// The recorded files are first checked against the manifest hashes, so this is the
// same corpus the Rust reference verifies against.
func TestGoldenCorpus(t *testing.T) {
	root := repoRoot(t)
	rows := readManifest(t, root)
	materialise(t, root, rows)
	for _, row := range rows {
		row := row
		t.Run(row.scenario, func(t *testing.T) {
			dir := filepath.Join(root, "corpus", row.scenario)
			in, err := os.ReadFile(filepath.Join(dir, "input.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			exp, err := os.ReadFile(filepath.Join(dir, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			if sha(in) != row.inputSHA {
				t.Fatalf("input.jsonl does not match manifest hash (regenerate with `plausibility-sim corpus update --write`)")
			}
			if sha(exp) != row.expectedSHA {
				t.Fatalf("expected.jsonl does not match manifest hash")
			}
			lines, err := ParseInput(bytes.NewReader(in))
			if err != nil {
				t.Fatal(err)
			}
			expected, err := ParseRecords(bytes.NewReader(exp))
			if err != nil {
				t.Fatal(err)
			}
			actual, err := RunStream(lines)
			if err != nil {
				t.Fatal(err)
			}
			// Normative: field-by-field comparison, f64 by bit pattern (ADR 4).
			if err := CompareRecords(expected, actual); err != nil {
				t.Fatal(err)
			}
			// Stronger, informative: Go writes the same bytes as the Rust writer.
			if got := sha(RecordsText(actual)); got != row.expectedSHA {
				t.Errorf("records equal field by field but Go JSON bytes differ from expected.jsonl")
			}
			t.Logf("%d input lines, %d records identical", len(lines), len(actual))
		})
	}
}

// TestJSONRoundTrip checks the Go writer and reader agree on every record of a scenario.
func TestJSONRoundTrip(t *testing.T) {
	root := repoRoot(t)
	rows := readManifest(t, root)
	materialise(t, root, rows)
	in, err := os.ReadFile(filepath.Join(root, "corpus", rows[0].scenario, "input.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	lines, err := ParseInput(bytes.NewReader(in))
	if err != nil {
		t.Fatal(err)
	}
	var b strings.Builder
	for i := range lines {
		b.WriteString(InputLineJSON(&lines[i]))
		b.WriteByte('\n')
	}
	if b.String() != string(in) {
		t.Fatal("input re-encoding is not byte-identical")
	}
	recs, _ := RunStream(lines)
	back, err := ParseRecords(bytes.NewReader(RecordsText(recs)))
	if err != nil {
		t.Fatal(err)
	}
	if err := CompareRecords(recs, back); err != nil {
		t.Fatal(err)
	}
}
