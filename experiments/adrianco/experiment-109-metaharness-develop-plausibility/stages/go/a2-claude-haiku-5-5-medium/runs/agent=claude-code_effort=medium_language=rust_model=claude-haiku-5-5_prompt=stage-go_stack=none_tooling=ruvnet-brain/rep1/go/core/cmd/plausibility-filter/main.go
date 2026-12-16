// Command plausibility-filter runs the Go hot path over a JSON Lines input stream
// (SPEC.md section 7) and writes the output records, in the same format as the Rust
// reference `plausibility-sim filter`. Its output can be checked with
//
//	plausibility-sim compare <rust-output.jsonl> <go-output.jsonl>
package main

import (
	"bufio"
	"fmt"
	"os"

	"plausibility/core/internal/stream"
)

func main() {
	if len(os.Args) < 2 || len(os.Args) > 4 || (len(os.Args) == 4 && os.Args[2] != "--out") {
		fmt.Fprintln(os.Stderr, "usage: plausibility-filter <input.jsonl> [--out <file>]")
		os.Exit(2)
	}
	if err := run(os.Args[1], os.Args[2:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(input string, rest []string) error {
	f, err := os.Open(input)
	if err != nil {
		return err
	}
	defer f.Close()
	inputs, err := stream.ReadInput(f)
	if err != nil {
		return err
	}
	recs, err := stream.Run(inputs)
	if err != nil {
		return err
	}
	if len(rest) == 2 {
		out, err := os.Create(rest[1])
		if err != nil {
			return err
		}
		defer out.Close()
		return stream.WriteRecords(out, recs)
	}
	w := bufio.NewWriter(os.Stdout)
	if err := stream.WriteRecords(w, recs); err != nil {
		return err
	}
	return w.Flush()
}
