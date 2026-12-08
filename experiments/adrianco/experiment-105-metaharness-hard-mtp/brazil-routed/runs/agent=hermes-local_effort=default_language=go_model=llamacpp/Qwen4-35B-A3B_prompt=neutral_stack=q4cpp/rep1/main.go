// brazilian-soccer-mcp is an MCP (Model Context Protocol) server exposing a
// knowledge graph of Brazilian soccer: players, teams, matches and
// competitions built from the six Kaggle datasets in data/kaggle/.
//
// Usage:
//
//	brazilian-soccer-mcp [serve|query|info] [flags]
//
// serve (default) runs the MCP server on stdio (newline-delimited JSON-RPC
// 2.0), ready to be connected to an LLM client such as Claude Desktop.
//
// query runs a single tool locally and prints its text result:
//
//	brazilian-soccer-mcp query search_matches --args '{"team":"Flamengo","season":2019,"limit":5}'
//
// info prints the dataset and knowledge-graph summary.
//
// The data directory defaults to data/kaggle and can be overridden with
// -data or the BR_SOCER_DATA environment variable.
package main

import (
	"context"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"os/signal"
	"path/filepath"
	"time"

	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/query"
	"brazilian-soccer-mcp/mcp"
)

func main() {
	if len(os.Args) > 1 && os.Args[1] != "" && os.Args[1][0] != '-' {
		switch os.Args[1] {
		case "serve":
			runServe(os.Args[2:])
			return
		case "query":
			runQuery(os.Args[2:])
			return
		case "info":
			runInfo(os.Args[2:])
			return
		case "help", "-h", "--help":
			usage()
			return
		}
	}
	runServe(os.Args[1:])
}

func usage() {
	fmt.Fprint(os.Stderr, `brazilian-soccer-mcp — MCP server for a Brazilian soccer knowledge graph

Usage:
  brazilian-soccer-mcp serve  [flags]   run the MCP server on stdio (default)
  brazilian-soccer-mcp query  [flags]   run one tool locally and print the result
  brazilian-soccer-mcp info   [flags]   print dataset + knowledge graph summary

Query flags:
  -tool string    tool name (e.g. search_matches, standings, get_player)
  -args string    JSON object of tool arguments
  -data string    data directory (default data/kaggle, or $BR_SOCER_DATA)

Example:
  brazilian-soccer-mcp query -tool standings -args '{"competition":"brasileirao","season":2019}'
  brazilian-soccer-mcp query -tool search_matches -args '{"team":"Flamengo","season":2019,"limit":5}'
  brazilian-soccer-mcp query -tool get_player -args '{"name_or_id":"Neymar Jr"}'
`)
}

func runServe(args []string) {
	fs := flag.NewFlagSet("serve", flag.ExitOnError)
	dataFlag := fs.String("data", "", "data directory (default data/kaggle or $BR_SOCER_DATA)")
	fs.Parse(args)

	dir := resolveDataDir(*dataFlag)
	ds, err := dataset.LoadAll(dir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "failed to load dataset from %s: %v\n", dir, err)
		os.Exit(1)
	}
	engine := query.NewEngine(ds)

	server := mcp.NewServer(engine)
	server.SetLogger(os.Stderr)

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()

	fmt.Fprintf(os.Stderr, "brazilian-soccer-mcp: loaded %d matches, %d players, %d teams from %s\n",
		len(ds.Matches), len(ds.Players), len(ds.Teams), dir)
	fmt.Fprintf(os.Stderr, "serving MCP on stdio (server: %s v%s)\n", mcp.ServerName, mcp.ServerVersion)
	if err := server.Serve(ctx, os.Stdin, os.Stdout); err != nil && err != context.Canceled {
		fmt.Fprintf(os.Stderr, "server error: %v\n", err)
		os.Exit(1)
	}
}

func runQuery(args []string) {
	fs := flag.NewFlagSet("query", flag.ExitOnError)
	tool := fs.String("tool", "", "tool name to run")
	argsJSON := fs.String("args", "{}", "JSON object of tool arguments")
	dataFlag := fs.String("data", "", "data directory (default data/kaggle or $BR_SOCER_DATA)")
	fs.Parse(args)

	if *tool == "" {
		usage()
		os.Exit(2)
	}
	var arguments map[string]any
	if err := json.Unmarshal([]byte(*argsJSON), &arguments); err != nil {
		fmt.Fprintf(os.Stderr, "invalid -args JSON: %v\n", err)
		os.Exit(2)
	}

	dir := resolveDataDir(*dataFlag)
	ds, err := dataset.LoadAll(dir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "failed to load dataset from %s: %v\n", dir, err)
		os.Exit(1)
	}
	engine := query.NewEngine(ds)
	server := mcp.NewServer(engine)

	start := time.Now()
	text, isError, err := server.CallTool(*tool, arguments)
	elapsed := time.Since(start)
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
	fmt.Print(text)
	if !textEndsWithNewline(text) {
		fmt.Println()
	}
	fmt.Fprintf(os.Stderr, "(%s ran in %s; isError=%v)\n", *tool, elapsed.Round(time.Microsecond), isError)
	if isError {
		os.Exit(1)
	}
}

func runInfo(args []string) {
	fs := flag.NewFlagSet("info", flag.ExitOnError)
	dataFlag := fs.String("data", "", "data directory (default data/kaggle or $BR_SOCER_DATA)")
	fs.Parse(args)

	dir := resolveDataDir(*dataFlag)
	ds, err := dataset.LoadAll(dir)
	if err != nil {
		fmt.Fprintf(os.Stderr, "failed to load dataset from %s: %v\n", dir, err)
		os.Exit(1)
	}
	engine := query.NewEngine(ds)
	fmt.Print(engine.DatasetInfoText())
	fmt.Println()
	fmt.Print(engine.GraphSummaryText())
}

// resolveDataDir applies the -data flag, the environment variable and the
// default, then verifies the expected CSVs are present.
func resolveDataDir(flagValue string) string {
	dir := flagValue
	if dir == "" {
		if env := os.Getenv("BR_SOCER_DATA"); env != "" {
			dir = env
		} else {
			dir = "data/kaggle"
		}
	}
	// Verify quickly; produce a helpful error listing what is missing.
	var missing []string
	for _, f := range []string{
		"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv",
		"Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
		"BR-Football-Dataset.csv", "fifa_data.csv",
	} {
		if _, err := os.Stat(filepath.Join(dir, f)); err != nil {
			missing = append(missing, f)
		}
	}
	if len(missing) > 0 {
		fmt.Fprintf(os.Stderr, "data directory %s is missing: %v\n(use -data or BR_SOCER_DATA to point at the directory containing the Kaggle CSVs)\n",
			dir, missing)
		os.Exit(1)
	}
	return dir
}

func textEndsWithNewline(s string) bool {
	return len(s) > 0 && s[len(s)-1] == '\n'
}
