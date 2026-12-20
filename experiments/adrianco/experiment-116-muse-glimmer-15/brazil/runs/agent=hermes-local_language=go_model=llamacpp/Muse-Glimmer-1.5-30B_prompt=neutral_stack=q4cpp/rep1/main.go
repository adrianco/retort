package main

import (
	"flag"
	"fmt"
	"os"
)

const version = "1.0.0"

func main() {
	dataDir := flag.String("data", "data/kaggle", "directory containing the six Kaggle CSV files")
	showVersion := flag.Bool("version", false, "print version and exit")
	flag.Parse()
	if *showVersion {
		fmt.Println("brazilian-soccer-mcp " + version)
		return
	}
	store, err := Load(*dataDir)
	if err != nil {
		fmt.Fprintln(os.Stderr, "failed to load data:", err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "brazilian-soccer-mcp %s: loaded %d matches, %d players from %s\n", version, len(store.Matches), len(store.Players), *dataDir)
	(&MCPServer{store: store, version: version}).Serve(os.Stdin, os.Stdout)
}
