// Command plausibility-conform runs the Go hot path over a corpus input
// stream and compares the output with expected.jsonl (ADR 4).
//
//	plausibility-conform corpus/missing/input.jsonl corpus/missing/expected.jsonl
package main

import (
	"fmt"
	"os"

	"plausibility/core"
)

func main() {
	if len(os.Args) != 3 {
		fmt.Fprintln(os.Stderr, "usage: plausibility-conform input.jsonl expected.jsonl")
		os.Exit(2)
	}
	in, err := os.Open(os.Args[1])
	check(err)
	ops, err := core.ReadOps(in)
	check(err)
	ex, err := os.Open(os.Args[2])
	check(err)
	want, err := core.ReadRecords(ex)
	check(err)
	got := core.RunOps(ops)
	if d := core.Diff(got, want); d != "" {
		fmt.Println("FAIL", d)
		os.Exit(1)
	}
	fmt.Printf("ok %d records identical\n", len(got))
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
}
