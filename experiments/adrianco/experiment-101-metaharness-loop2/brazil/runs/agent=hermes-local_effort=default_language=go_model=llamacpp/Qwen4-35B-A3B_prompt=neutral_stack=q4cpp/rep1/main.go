// brazilian-soccer-mcp is a Model Context Protocol server that exposes the
// provided Brazilian soccer datasets (Brasileirão, Copa do Brasil, Copa
// Libertadores, Série B/C and the FIFA player database) as queryable tools
// over a normalized knowledge graph.
//
// Usage:
//
//	brazilian-soccer-mcp [-data data/kaggle]
//
// The server speaks JSON-RPC 2.0 (MCP) on stdin/stdout, one message per line.
// Diagnostics go to stderr so stdout stays protocol-clean.
package main

import (
	"flag"
	"fmt"
	"os"
	"os/signal"
	"syscall"

	"brazilian-soccer-mcp/internal/mcp"
	"brazilian-soccer-mcp/internal/store"
)

func main() {
	dataDir := flag.String("data", "", "directory containing the Kaggle CSV datasets (default: $BRASIL_SOCCER_DATA or data/kaggle)")
	showVersion := flag.Bool("version", false, "print version and exit")
	flag.Parse()

	if *showVersion {
		fmt.Printf("%s %s\n", mcp.ServerName, mcp.ServerVersion)
		return
	}

	dir := *dataDir
	if dir == "" {
		dir = os.Getenv("BRASIL_SOCCER_DATA")
	}
	if dir == "" {
		dir = "data/kaggle"
	}

	st, err := store.Load(dir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "%s: failed to load datasets from %s: %v\n", mcp.ServerName, dir, err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "%s %s: loaded %d matches (%d cross-file duplicates removed, %d score mismatches), "+
		"%d players, graph: %d nodes / %d edges, in %v\n",
		mcp.ServerName, mcp.ServerVersion,
		len(st.Matches), st.DuplicatesRemoved, st.ScoreMismatches,
		len(st.Players()), st.Graph().NodeCount(), st.Graph().EdgeCount(),
		st.LoadDuration.Round(1000000))

	// Exit cleanly on SIGINT/SIGTERM (clients normally just close stdin).
	sig := make(chan os.Signal, 1)
	signal.Notify(sig, syscall.SIGINT, syscall.SIGTERM)
	go func() {
		<-sig
		os.Exit(0)
	}()

	srv := mcp.NewServer(st, os.Stdout, os.Stderr)
	if err := srv.Serve(os.Stdin); err != nil {
		fmt.Fprintf(os.Stderr, "%s: server error: %v\n", mcp.ServerName, err)
		os.Exit(1)
	}
}
