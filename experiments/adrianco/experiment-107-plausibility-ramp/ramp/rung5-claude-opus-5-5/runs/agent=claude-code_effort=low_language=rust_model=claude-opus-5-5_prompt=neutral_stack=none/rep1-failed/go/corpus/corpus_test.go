package corpus

import (
	"bufio"
	"bytes"
	"os"
	"path/filepath"
	"testing"

	"github.com/plausibility/plausibility/go/core"
)

const root = "../../corpus"

func readOutputs(t *testing.T, path string) []core.Output {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var v []core.Output
	for i, line := range bytes.Split(data, []byte("\n")) {
		if len(bytes.TrimSpace(line)) == 0 {
			continue
		}
		o, err := ParseOutput(line)
		if err != nil {
			t.Fatalf("%s line %d: %v", path, i+1, err)
		}
		v = append(v, o)
	}
	return v
}

// TestGoldenCorpus: the Go hot path reproduces every expected.jsonl (ADR 4 layer 1).
func TestGoldenCorpus(t *testing.T) {
	dirs, _ := filepath.Glob(filepath.Join(root, "*", "expected.jsonl"))
	n := 0
	for _, exp := range dirs {
		dir := filepath.Dir(exp)
		if filepath.Base(dir) == "differential_small" || filepath.Base(dir) == "differential" {
			continue
		}
		n++
		t.Run(filepath.Base(dir), func(t *testing.T) {
			f, err := os.Open(filepath.Join(dir, "input.jsonl"))
			if err != nil {
				t.Fatal(err)
			}
			defer f.Close()
			in, err := ParseInputs(f)
			if err != nil {
				t.Fatal(err)
			}
			if err := Compare(readOutputs(t, exp), RunStream(in)); err != nil {
				t.Fatal(err)
			}
		})
	}
	if n < 11 {
		t.Fatalf("expected at least 11 golden scenarios, found %d", n)
	}
}

func splitStreams(t *testing.T, dir string) ([][]Input, [][]core.Output) {
	f, err := os.Open(filepath.Join(dir, "input.jsonl"))
	if err != nil {
		t.Skip("no differential corpus at", dir)
	}
	defer f.Close()
	all, err := ParseInputs(f)
	if err != nil {
		t.Fatal(err)
	}
	var ins [][]Input
	for _, in := range all {
		if in.T == "stream" {
			ins = append(ins, nil)
			continue
		}
		ins[len(ins)-1] = append(ins[len(ins)-1], in)
	}
	ef, _ := os.Open(filepath.Join(dir, "expected.jsonl"))
	defer ef.Close()
	var outs [][]core.Output
	sc := bufio.NewScanner(ef)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	for sc.Scan() {
		line := sc.Bytes()
		if bytes.HasPrefix(line, []byte(`{"stream"`)) {
			outs = append(outs, nil)
			continue
		}
		o, err := ParseOutput(line)
		if err != nil {
			t.Fatal(err)
		}
		outs[len(outs)-1] = append(outs[len(outs)-1], o)
	}
	return ins, outs
}

// TestDifferential: edge-case streams from the Rust generator (ADR 4 layer 2).
func TestDifferential(t *testing.T) {
	for _, d := range []string{"differential_small", "differential"} {
		dir := filepath.Join(root, d)
		if _, err := os.Stat(dir); err != nil {
			continue
		}
		ins, outs := splitStreams(t, dir)
		if len(ins) != len(outs) || len(ins) == 0 {
			t.Fatalf("%s: %d input streams, %d output streams", d, len(ins), len(outs))
		}
		for i := range ins {
			if err := Compare(outs[i], RunStream(ins[i])); err != nil {
				t.Fatalf("%s stream %d: %v", d, i, err)
			}
		}
		t.Logf("%s: %d streams identical", d, len(ins))
	}
}

func TestOutputRoundTrip(t *testing.T) {
	o := core.Output{Series: 18446744073709551615, Kind: core.KindSummary, TimeNs: -1, Value: 0.1, Count: 2, Sum: 1e300, Min: -0.0, Max: 5e-324,
		Verdict: core.Verdict{Confidence: 3, Action: core.ActSummarise, Flags: 0x800, Suppressed: 1, FormatVersion: 1, Rung: core.RungSummarise}}
	back, err := ParseOutput([]byte(WriteOutput(&o)))
	if err != nil || !Equal(&o, &back) {
		t.Fatalf("%v %+v", err, back)
	}
}
