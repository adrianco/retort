// plcmp compares two output.jsonl files field by field (ADR 4).
// Usage: plcmp <expected.jsonl> <actual.jsonl>; exit 1 on any difference.
package main

import (
	"bufio"
	"fmt"
	"os"

	"github.com/plausibility/plausibility/go/core"
)

func read(p string) []string {
	f, err := os.Open(p)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	defer f.Close()
	var l []string
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 1<<20), 1<<26)
	for sc.Scan() {
		l = append(l, sc.Text())
	}
	return l
}

func main() {
	if len(os.Args) != 3 {
		fmt.Fprintln(os.Stderr, "usage: plcmp <expected> <actual>")
		os.Exit(2)
	}
	a, b := read(os.Args[1]), read(os.Args[2])
	if len(a) != len(b) {
		fmt.Printf("record count differs: %d vs %d\n", len(a), len(b))
		os.Exit(1)
	}
	for i := range a {
		if d := core.CompareLines(a[i], b[i]); d != "" {
			fmt.Printf("record %d differs (%s)\n  %s\n  %s\n", i+1, d, a[i], b[i])
			os.Exit(1)
		}
	}
}
