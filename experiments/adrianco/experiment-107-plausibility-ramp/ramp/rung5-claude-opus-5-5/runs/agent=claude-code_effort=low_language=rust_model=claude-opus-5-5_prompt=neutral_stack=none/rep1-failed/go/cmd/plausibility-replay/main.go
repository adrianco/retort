// Command plausibility-replay runs the Go hot path over an input stream
// (JSON Lines) and writes output records to stdout.
package main

import (
	"bufio"
	"fmt"
	"os"

	"github.com/plausibility/plausibility/go/corpus"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: plausibility-replay <input.jsonl>")
		os.Exit(2)
	}
	f, err := os.Open(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	in, err := corpus.ParseInputs(f)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	w := bufio.NewWriter(os.Stdout)
	defer w.Flush()
	outs := corpus.RunStream(in)
	for i := range outs {
		fmt.Fprintln(w, corpus.WriteOutput(&outs[i]))
	}
}
