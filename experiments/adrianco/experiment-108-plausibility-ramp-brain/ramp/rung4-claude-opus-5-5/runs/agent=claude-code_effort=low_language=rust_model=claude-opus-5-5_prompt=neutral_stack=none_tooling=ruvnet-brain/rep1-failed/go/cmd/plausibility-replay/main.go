// Command plausibility-replay runs a hot-path input stream (JSON Lines on
// stdin or a file) through the Go core and prints output records.
package main

import (
	"bufio"
	"fmt"
	"io"
	"os"

	"github.com/plausibility/plausibility/go/core"
)

func main() {
	var in io.Reader = os.Stdin
	if len(os.Args) > 1 {
		f, err := os.Open(os.Args[1])
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		defer f.Close()
		in = f
	}
	w := bufio.NewWriter(os.Stdout)
	defer w.Flush()
	err := core.RunStream(in, func(r *core.Record) {
		w.Write(core.MarshalRecord(r))
		w.WriteByte('\n')
	})
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
