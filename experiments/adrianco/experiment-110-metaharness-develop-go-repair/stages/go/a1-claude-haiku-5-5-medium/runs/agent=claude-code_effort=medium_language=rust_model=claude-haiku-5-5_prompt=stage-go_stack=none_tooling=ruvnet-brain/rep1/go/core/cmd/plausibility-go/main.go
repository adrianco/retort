// Command plausibility-go runs the Go hot path over a JSON Lines input stream and
// writes the output records, in the same format as `plausibility-sim filter`, so the
// two can be compared with `plausibility-sim compare` (ADR 4).
//
//	plausibility-go filter <input.jsonl> [--out <file>]
package main

import (
	"bufio"
	"fmt"
	"os"

	core "plausibility/core"
)

func usage() {
	fmt.Fprintln(os.Stderr, "usage: plausibility-go filter <input.jsonl> [--out <file>]")
	os.Exit(2)
}

func main() {
	if len(os.Args) < 3 || os.Args[1] != "filter" {
		usage()
	}
	in, err := os.Open(os.Args[2])
	if err != nil {
		fail(err)
	}
	defer in.Close()
	lines, err := core.ParseInput(in)
	if err != nil {
		fail(err)
	}

	out := os.Stdout
	if len(os.Args) == 5 && os.Args[3] == "--out" {
		f, err := os.Create(os.Args[4])
		if err != nil {
			fail(err)
		}
		defer f.Close()
		out = f
	} else if len(os.Args) != 3 {
		usage()
	}
	w := bufio.NewWriter(out)
	buf := make([]byte, 0, 512)
	err = core.Replay(lines, func(r *core.Record) {
		buf = core.AppendRecordJSON(buf[:0], r)
		buf = append(buf, '\n')
		w.Write(buf)
	})
	if err != nil {
		fail(err)
	}
	if err := w.Flush(); err != nil {
		fail(err)
	}
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "plausibility-go:", err)
	os.Exit(1)
}
