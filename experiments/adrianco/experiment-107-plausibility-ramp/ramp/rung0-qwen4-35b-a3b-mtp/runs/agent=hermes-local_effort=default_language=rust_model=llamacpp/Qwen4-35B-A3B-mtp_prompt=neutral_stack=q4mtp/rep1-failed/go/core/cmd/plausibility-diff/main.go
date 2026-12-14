// plausibility-diff — the Go side of the differential testing harness
// (ADR 4, TASK.md milestone 3/4).
//
// Runs the Go hot path over a corpus row directory (input.jsonl + table.json)
// through the §8 driver contract and writes the record stream (the §9.2
// expected.jsonl shape) to stdout, so the Rust side can compare byte-for-byte.
//
// usage:
//
//	plausibility-diff <dir>            # dir contains input.jsonl + table.json
//	plausibility-diff -in f -table f   # explicit files
//	plausibility-diff -out f <dir>     # write records to f instead of stdout
//
// Exit codes: 0 ok, 2 usage/parse error.

package main

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"

	core "plausibility.local/core"
)

func main() {
	inPath := flag.String("in", "", "input.jsonl path (default: <dir>/input.jsonl)")
	tablePath := flag.String("table", "", "table.json path (default: <dir>/table.json)")
	outPath := flag.String("out", "", "output file (default: stdout)")
	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "usage: plausibility-diff [-in input.jsonl] [-table table.json] [-out records.jsonl] <dir>\n")
		flag.PrintDefaults()
	}
	flag.Parse()

	dir := flag.Arg(0)
	in := *inPath
	table := *tablePath
	if dir != "" {
		if in == "" {
			in = filepath.Join(dir, "input.jsonl")
		}
		if table == "" {
			table = filepath.Join(dir, "table.json")
		}
	}
	if in == "" || table == "" {
		fmt.Fprintln(os.Stderr, "plausibility-diff: need a directory or -in/-table")
		os.Exit(2)
	}

	inputBytes, err := os.ReadFile(in)
	if err != nil {
		fmt.Fprintf(os.Stderr, "plausibility-diff: read %s: %v\n", in, err)
		os.Exit(2)
	}
	tableBytes, err := os.ReadFile(table)
	if err != nil {
		fmt.Fprintf(os.Stderr, "plausibility-diff: read %s: %v\n", table, err)
		os.Exit(2)
	}

	tbl, err := core.LoadTable(string(tableBytes))
	if err != nil {
		fmt.Fprintf(os.Stderr, "plausibility-diff: table: %v\n", err)
		os.Exit(2)
	}
	events, err := core.ParseInput(string(inputBytes))
	if err != nil {
		fmt.Fprintf(os.Stderr, "plausibility-diff: input: %v\n", err)
		os.Exit(2)
	}
	records := core.RunDriver(tbl, events)
	out := core.DriverJSONL(records)

	if *outPath != "" {
		if err := os.WriteFile(*outPath, []byte(out), 0o644); err != nil {
			fmt.Fprintf(os.Stderr, "plausibility-diff: write %s: %v\n", *outPath, err)
			os.Exit(2)
		}
		return
	}
	fmt.Print(out)
}
