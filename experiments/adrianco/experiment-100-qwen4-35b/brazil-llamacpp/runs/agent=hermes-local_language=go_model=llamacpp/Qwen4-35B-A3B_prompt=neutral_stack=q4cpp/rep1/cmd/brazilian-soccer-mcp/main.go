// Command brazilian-soccer-mcp runs the Brazilian Soccer MCP server.
//
// It loads the six Kaggle CSV datasets from -data (default "data/kaggle")
// and speaks Model Context Protocol (JSON-RPC 2.0, newline-delimited) on
// stdin/stdout, exposing tools for match search, head-to-head records,
// team statistics, calculated standings, league statistics and player
// lookup. Progress and diagnostics go to stderr, as the MCP stdio
// transport requires stdout to carry protocol messages only.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"os"
	"time"

	"brazilian-soccer-mcp/internal/data"
	"brazilian-soccer-mcp/internal/mcp"
	"brazilian-soccer-mcp/internal/query"
)

func main() {
	dataDir := flag.String("data", "data/kaggle", "directory containing the Kaggle CSV datasets")
	flag.Parse()

	start := time.Now()
	store, err := data.LoadAll(*dataDir)
	if err != nil {
		fmt.Fprintln(os.Stderr, "failed to load datasets:", err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "loaded %d matches and %d players from %s in %s\n",
		len(store.Matches), len(store.Players), *dataDir, time.Since(start).Round(time.Millisecond))

	q := query.New(store.Matches, store.Players)
	srv := mcp.New(q)

	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 0, 64*1024), 8*1024*1024)
	out := bufio.NewWriter(os.Stdout)
	for scanner.Scan() {
		if resp := srv.HandleMessage(scanner.Bytes()); resp != nil {
			out.Write(resp)
			out.WriteByte('\n')
			out.Flush()
		}
	}
	if err := scanner.Err(); err != nil {
		fmt.Fprintln(os.Stderr, "stdin read error:", err)
		os.Exit(1)
	}
}
