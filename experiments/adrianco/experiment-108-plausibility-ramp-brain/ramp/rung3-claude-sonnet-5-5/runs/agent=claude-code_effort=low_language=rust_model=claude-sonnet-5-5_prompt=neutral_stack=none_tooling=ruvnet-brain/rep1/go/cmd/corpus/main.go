// corpus runs the Go hot path over an input.jsonl and writes records, or
// compares two record files (ADR 4).
package main

import (
	"bufio"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"plausibility/core"
	"plausibility/jsonl"
)

func main() {
	if len(os.Args) == 4 && os.Args[1] == "run" {
		in, err := os.Open(os.Args[2])
		check(err)
		recs, err := jsonl.RunStream(in)
		check(err)
		out, err := os.Create(os.Args[3])
		check(err)
		w := bufio.NewWriter(out)
		for i := range recs {
			jsonl.WriteRecord(w, &recs[i])
		}
		check(w.Flush())
		return
	}
	if len(os.Args) == 4 && os.Args[1] == "compare" {
		load := func(p string) []core.Record {
			f, err := os.Open(p)
			check(err)
			r, err := jsonl.ParseRecords(f)
			check(err)
			return r
		}
		a, b := load(os.Args[2]), load(os.Args[3])
		if len(a) != len(b) {
			fmt.Printf("record count differs: %d vs %d\n", len(a), len(b))
			os.Exit(1)
		}
		for i := range a {
			if !jsonl.Equal(&a[i], &b[i]) {
				fmt.Printf("record %d differs:\n  %+v\n  %+v\n", i, a[i], b[i])
				os.Exit(1)
			}
		}
		fmt.Printf("identical (%d records)\n", len(a))
		return
	}
	if len(os.Args) == 3 && os.Args[1] == "diff" {
		files, _ := filepath.Glob(filepath.Join(os.Args[2], "*.input.jsonl"))
		bad := 0
		for _, in := range files {
			f, err := os.Open(in)
			check(err)
			got, err := jsonl.RunStream(f)
			f.Close()
			check(err)
			ef, err := os.Open(strings.TrimSuffix(in, ".input.jsonl") + ".expected.jsonl")
			check(err)
			want, err := jsonl.ParseRecords(ef)
			ef.Close()
			check(err)
			ok := len(got) == len(want)
			for i := 0; ok && i < len(got); i++ {
				ok = jsonl.Equal(&got[i], &want[i])
			}
			if !ok {
				bad++
				fmt.Println("DIFF", in)
			}
		}
		fmt.Printf("%d streams, %d differ\n", len(files), bad)
		if bad > 0 {
			os.Exit(1)
		}
		return
	}
	fmt.Fprintln(os.Stderr, "usage: corpus run <input.jsonl> <out.jsonl> | corpus compare <a.jsonl> <b.jsonl>")
	os.Exit(2)
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, "error:", err)
		os.Exit(1)
	}
}
