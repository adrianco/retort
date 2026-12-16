package stream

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

func repoRoot(t *testing.T) string {
	d, err := filepath.Abs("../../..")
	if err != nil {
		t.Fatal(err)
	}
	return d
}

type row struct{ name, inSHA, expSHA string }

func manifest(t *testing.T, root string) []row {
	b, err := os.ReadFile(filepath.Join(root, "corpus/manifest.tsv"))
	if err != nil {
		t.Fatal(err)
	}
	var rows []row
	for i, l := range strings.Split(strings.TrimSpace(string(b)), "\n") {
		if i == 0 {
			continue
		}
		c := strings.Split(l, "\t")
		rows = append(rows, row{c[0], c[3], c[4]})
	}
	return rows
}

// materialise runs the Rust corpus tool if the recorded files are absent (they are git-ignored).
func materialise(t *testing.T, root string, rows []row) {
	for _, r := range rows {
		if _, err := os.Stat(filepath.Join(root, "corpus", r.name, "expected.jsonl")); err != nil {
			t.Logf("corpus files missing; running plausibility-sim corpus update --write")
			cmd := exec.Command("cargo", "run", "--release", "-q", "-p", "plausibility-sim", "--", "corpus", "update", "--write")
			cmd.Dir = root
			if out, err := cmd.CombinedOutput(); err != nil {
				t.Fatalf("materialising corpus: %v\n%s", err, out)
			}
			return
		}
	}
}

func sha(b []byte) string { s := sha256.Sum256(b); return hex.EncodeToString(s[:]) }

// TestGoldenCorpus: the Go hot path reproduces every expected.jsonl of the golden corpus
// field by field (ADR 4), after checking the files against the manifest hashes.
func TestGoldenCorpus(t *testing.T) {
	root := repoRoot(t)
	rows := manifest(t, root)
	if len(rows) == 0 {
		t.Fatal("empty manifest")
	}
	materialise(t, root, rows)
	for _, r := range rows {
		t.Run(r.name, func(t *testing.T) {
			dir := filepath.Join(root, "corpus", r.name)
			in, err := os.ReadFile(filepath.Join(dir, "input.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			ex, err := os.ReadFile(filepath.Join(dir, "expected.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			if sha(in) != r.inSHA || sha(ex) != r.expSHA {
				t.Fatalf("corpus files do not match manifest hashes; rerun `plausibility-sim corpus update --write`")
			}
			lines, err := ReadInput(bytes.NewReader(in))
			if err != nil {
				t.Fatal(err)
			}
			exp, err := ReadRecords(bytes.NewReader(ex))
			if err != nil {
				t.Fatal(err)
			}
			act, err := Run(lines)
			if err != nil {
				t.Fatal(err)
			}
			if err := Compare(exp, act); err != nil {
				t.Fatal(err)
			}
			// Re-encoding the Go output and parsing it back is lossless.
			var buf bytes.Buffer
			for i := range act {
				buf.WriteString(RecordJSON(&act[i]))
				buf.WriteByte('\n')
			}
			back, err := ReadRecords(&buf)
			if err != nil {
				t.Fatal(err)
			}
			if err := Compare(act, back); err != nil {
				t.Fatal(err)
			}
		})
	}
}
