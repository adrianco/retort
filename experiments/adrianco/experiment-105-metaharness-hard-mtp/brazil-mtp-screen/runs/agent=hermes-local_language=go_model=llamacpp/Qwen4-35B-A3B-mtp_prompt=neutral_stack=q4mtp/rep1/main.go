// Command brazilian-soccer-mcp runs the Brazilian Soccer MCP server.
//
// It loads the six Kaggle datasets from --data (default "data/kaggle",
// located by walking up from the working directory if needed) and serves
// the Model Context Protocol over stdio: JSON-RPC 2.0 messages framed
// with Content-Length headers, as specified at https://modelcontextprotocol.io.
//
// Usage:
//
//	go run . --data data/kaggle
//
// Diagnostics go to stderr; stdout carries only protocol traffic.
package main

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"

	"brazilian-soccer-mcp/mcpserver"
	"brazilian-soccer-mcp/store"
)

func main() {
	dataDir := flag.String("data", "", "directory containing the dataset CSVs (default: data/kaggle, searched upwards)")
	showVersion := flag.Bool("version", false, "print version and exit")
	flag.Parse()

	if *showVersion {
		fmt.Printf("%s %s\n", mcpserver.ServerName, mcpserver.ServerVersion)
		return
	}

	dir, err := resolveDataDir(*dataDir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}

	st, err := store.Load(dir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "error loading datasets from %s: %v\n", dir, err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "%s %s: loaded %d matches from %d match datasets and %d players from %s\n",
		mcpserver.ServerName, mcpserver.ServerVersion,
		len(st.Matches), len(st.Datasets)-1, len(st.Players), dir)
	fmt.Fprintf(os.Stderr, "serving MCP over stdio (initialize, tools/list, tools/call, ...)\n")

	srv := mcpserver.New(st)
	if err := srv.Serve(os.Stdin, os.Stdout); err != nil {
		fmt.Fprintf(os.Stderr, "server error: %v\n", err)
		os.Exit(1)
	}
}

// resolveDataDir picks the dataset directory: the flag value when given,
// otherwise "data/kaggle" relative to the working directory, otherwise the
// first "data/kaggle" found by walking up (so the binary works from
// subdirectories such as the package test directories).
func resolveDataDir(flagValue string) (string, error) {
	if flagValue != "" {
		if info, err := os.Stat(filepath.Join(flagValue, "Brasileirao_Matches.csv")); err != nil || info.IsDir() {
			return "", fmt.Errorf("dataset file Brasileirao_Matches.csv not found in %s", flagValue)
		}
		return flagValue, nil
	}
	cwd, err := os.Getwd()
	if err != nil {
		return "", err
	}
	dir := cwd
	for {
		candidate := filepath.Join(dir, "data", "kaggle")
		if _, err := os.Stat(filepath.Join(candidate, "Brasileirao_Matches.csv")); err == nil {
			return candidate, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", fmt.Errorf("data/kaggle not found from %s; pass --data", cwd)
		}
		dir = parent
	}
}
