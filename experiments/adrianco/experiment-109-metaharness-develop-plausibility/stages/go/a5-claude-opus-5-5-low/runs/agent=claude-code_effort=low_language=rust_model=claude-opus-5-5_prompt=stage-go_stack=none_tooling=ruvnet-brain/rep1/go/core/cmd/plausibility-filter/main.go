// Command plausibility-filter runs the Go hot path over a JSON Lines input stream
// (SPEC.md 7.1) and writes the output records (7.2), like `plausibility-sim filter`.
//
//	plausibility-filter <input.jsonl> [--out <file>]
//	plausibility-filter compare <expected.jsonl> <input.jsonl>
package main

import (
	"bufio"
	"fmt"
	"os"

	"plausibility/core/stream"
)

func die(err error) {
	fmt.Fprintln(os.Stderr, "error:", err)
	os.Exit(1)
}

func run(path string) []byte {
	fh, err := os.Open(path)
	if err != nil {
		die(err)
	}
	defer fh.Close()
	lines, err := stream.ReadInput(fh)
	if err != nil {
		die(err)
	}
	recs, err := stream.Run(lines)
	if err != nil {
		die(err)
	}
	var buf []byte
	for i := range recs {
		buf = append(buf, stream.RecordJSON(&recs[i])...)
		buf = append(buf, '\n')
	}
	return buf
}

func main() {
	args := os.Args[1:]
	if len(args) == 3 && args[0] == "compare" {
		fh, err := os.Open(args[1])
		if err != nil {
			die(err)
		}
		exp, err := stream.ReadRecords(fh)
		if err != nil {
			die(err)
		}
		in, err := os.Open(args[2])
		if err != nil {
			die(err)
		}
		lines, err := stream.ReadInput(in)
		if err != nil {
			die(err)
		}
		act, _ := stream.Run(lines)
		if err := stream.Compare(exp, act); err != nil {
			die(err)
		}
		fmt.Printf("ok: %d records identical\n", len(act))
		return
	}
	if len(args) != 1 && !(len(args) == 3 && args[1] == "--out") {
		fmt.Fprintln(os.Stderr, "usage: plausibility-filter <input.jsonl> [--out <file>] | compare <expected.jsonl> <input.jsonl>")
		os.Exit(2)
	}
	out := run(args[0])
	if len(args) == 3 {
		if err := os.WriteFile(args[2], out, 0o644); err != nil {
			die(err)
		}
		return
	}
	w := bufio.NewWriter(os.Stdout)
	w.Write(out)
	w.Flush()
}
