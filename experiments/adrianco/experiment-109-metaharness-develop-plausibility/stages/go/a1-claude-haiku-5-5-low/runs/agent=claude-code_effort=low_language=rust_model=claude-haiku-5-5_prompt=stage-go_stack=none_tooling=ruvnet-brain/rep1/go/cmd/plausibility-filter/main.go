// Command plausibility-filter runs the Go hot path over a JSON Lines input stream and
// writes the output records (SPEC.md section 7), in the same format as the Rust
// reference, so the two can be compared with `plausibility-sim compare`.
//
//	plausibility-filter filter <input.jsonl> [--out <file>]
package main

import (
	"bufio"
	"fmt"
	"io"
	"os"

	"plausibility/core"
)

func usage() {
	fmt.Fprintln(os.Stderr, "usage: plausibility-filter filter <input.jsonl> [--out <file>]")
	os.Exit(2)
}

func main() {
	if len(os.Args) < 3 || os.Args[1] != "filter" {
		usage()
	}
	in, err := os.Open(os.Args[2])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	defer in.Close()
	var out io.Writer = os.Stdout
	if len(os.Args) == 5 && os.Args[3] == "--out" {
		f, err := os.Create(os.Args[4])
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		defer f.Close()
		out = f
	} else if len(os.Args) != 3 {
		usage()
	}
	lines, err := core.ReadInput(in)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	recs, err := core.RunStream(lines)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	w := bufio.NewWriter(out)
	for i := range recs {
		fmt.Fprintln(w, core.RecordJSON(&recs[i]))
	}
	if err := w.Flush(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
