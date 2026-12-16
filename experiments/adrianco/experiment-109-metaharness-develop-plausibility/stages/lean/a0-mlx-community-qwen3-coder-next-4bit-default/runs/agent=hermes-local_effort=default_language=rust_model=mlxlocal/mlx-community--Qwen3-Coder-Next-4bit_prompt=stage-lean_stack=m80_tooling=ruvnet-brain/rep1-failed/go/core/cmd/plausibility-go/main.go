// Command plausibility-go runs the Go hot path over JSON Lines streams (SPEC.md 7).
//
//	plausibility-go filter <input.jsonl> [--out <file>]
//	plausibility-go compare <expected.jsonl> <actual.jsonl>
//	plausibility-go corpus verify [--root <dir>]
package main

import (
	"bufio"
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"plausibility/go/core"
)

const usage = `plausibility-go — Go port of the plausibility hot path

USAGE:
  plausibility-go filter <input.jsonl> [--out <file>]     run the Go hot path over a stream
  plausibility-go compare <expected.jsonl> <actual.jsonl> field-by-field conformance
  plausibility-go corpus verify [--root <dir>]            check the golden corpus (files must exist:
                                                          plausibility-sim corpus update --write)`

func opt(args []string, name string) string {
	for i, a := range args {
		if a == name && i+1 < len(args) {
			return args[i+1]
		}
	}
	return ""
}

func records(path string) ([]core.Record, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return core.ParseRecords(bytes.NewReader(b))
}

func filter(path string) ([]core.Record, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	lines, err := core.ParseInput(bytes.NewReader(b))
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	return core.RunStream(lines)
}

func run(args []string) (bool, error) {
	if len(args) == 0 {
		return false, fmt.Errorf("%s", usage)
	}
	switch args[0] {
	case "filter":
		if len(args) < 2 {
			return false, fmt.Errorf("input file required")
		}
		recs, err := filter(args[1])
		if err != nil {
			return false, err
		}
		text := core.RecordsText(recs)
		if o := opt(args, "--out"); o != "" {
			return true, os.WriteFile(o, text, 0o644)
		}
		w := bufio.NewWriter(os.Stdout)
		w.Write(text)
		return true, w.Flush()
	case "compare":
		if len(args) < 3 {
			return false, fmt.Errorf("expected and actual files required")
		}
		e, err := records(args[1])
		if err != nil {
			return false, err
		}
		a, err := records(args[2])
		if err != nil {
			return false, err
		}
		if err := core.CompareRecords(e, a); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return false, nil
		}
		fmt.Printf("identical: %d records\n", len(e))
		return true, nil
	case "corpus":
		if len(args) < 2 || args[1] != "verify" {
			return false, fmt.Errorf("%s", usage)
		}
		root := opt(args, "--root")
		if root == "" {
			root = "."
		}
		m, err := os.ReadFile(filepath.Join(root, "corpus", "manifest.tsv"))
		if err != nil {
			return false, err
		}
		ok := true
		n := 0
		for i, l := range strings.Split(strings.TrimSpace(string(m)), "\n") {
			f := strings.Split(l, "\t")
			if i == 0 || len(f) != 8 {
				continue
			}
			n++
			dir := filepath.Join(root, "corpus", f[0])
			in, err1 := os.ReadFile(filepath.Join(dir, "input.jsonl"))
			ex, err2 := os.ReadFile(filepath.Join(dir, "expected.jsonl"))
			if err1 != nil || err2 != nil {
				return false, fmt.Errorf("%s: recorded files missing; run `plausibility-sim corpus update --write`", f[0])
			}
			hi, he := sha256.Sum256(in), sha256.Sum256(ex)
			if hex.EncodeToString(hi[:]) != f[3] || hex.EncodeToString(he[:]) != f[4] {
				fmt.Fprintf(os.Stderr, "%s: recorded files do not match the manifest\n", f[0])
				ok = false
				continue
			}
			lines, err := core.ParseInput(bytes.NewReader(in))
			if err != nil {
				return false, err
			}
			exp, err := core.ParseRecords(bytes.NewReader(ex))
			if err != nil {
				return false, err
			}
			act, _ := core.RunStream(lines)
			if err := core.CompareRecords(exp, act); err != nil {
				fmt.Fprintf(os.Stderr, "%s: %v\n", f[0], err)
				ok = false
				continue
			}
			fmt.Printf("%s: %d records identical\n", f[0], len(act))
		}
		if ok {
			fmt.Printf("corpus verified (Go): %d scenarios\n", n)
		}
		return ok, nil
	}
	return false, fmt.Errorf("%s", usage)
}

func main() {
	ok, err := run(os.Args[1:])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	if !ok {
		os.Exit(1)
	}
}
