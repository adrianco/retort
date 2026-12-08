// Command brazilian-soccer-mcp is an MCP (Model Context Protocol) server
// that answers natural-language questions about Brazilian soccer from the
// provided Kaggle datasets.
//
// Usage:
//
//	brazilian-soccer-mcp              # serve MCP over stdio
//	brazilian-soccer-mcp -check       # load the datasets, print a summary, exit
//	brazilian-soccer-mcp -data DIR    # use DIR (a data/kaggle directory)
//
// The server writes protocol traffic to stdout and logs to stderr only.
package main

import (
	"context"
	"flag"
	"fmt"
	"log"
	"os"
	"os/signal"
	"path/filepath"
	"syscall"

	"github.com/modelcontextprotocol/go-sdk/mcp"

	"brazilian-soccer-mcp/internal/mcpserver"
	"brazilian-soccer-mcp/internal/query"
	"brazilian-soccer-mcp/internal/store"
)

func main() {
	// stdout is the MCP protocol channel: all logs go to stderr.
	log.SetOutput(os.Stderr)
	log.SetFlags(0)

	var (
		dataDir = flag.String("data", "", "path to the directory containing the Kaggle CSV files (default: auto-detect data/kaggle)")
		check   = flag.Bool("check", false, "load the datasets, print a summary and exit (no MCP traffic)")
		version = flag.Bool("version", false, "print the version and exit")
	)
	flag.Parse()

	if *version {
		fmt.Printf("%s %s\n", mcpserver.ServerName, mcpserver.ServerVersion)
		return
	}

	dir, err := resolveDataDir(*dataDir)
	if err != nil {
		log.Fatalf("dataset directory: %v", err)
	}
	log.Printf("loading datasets from %s ...", dir)
	st, err := store.NewStore(dir)
	if err != nil {
		log.Fatalf("loading datasets: %v", err)
	}
	log.Printf("loaded %d matches and %d players in %s",
		len(st.MatchesAll()), len(st.PlayersAll()), st.LoadDuration().Round(100*1000*1000))

	if *check {
		eng := query.New(st)
		info := eng.DatasetInfo()
		fmt.Printf("datasets OK: %d matches, %d players, %d teams, seasons %s\n",
			info.TotalMatches, info.TotalPlayers, info.TotalTeams, info.SeasonRange)
		for _, f := range info.Files {
			fmt.Printf("  %-38s %6d rows (%d impaired)\n", f.File, f.Rows, f.Impaired)
		}
		return
	}

	srv := mcpserver.New(st)
	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer stop()
	log.Printf("serving MCP over stdio (server %s %s)", mcpserver.ServerName, mcpserver.ServerVersion)
	if err := srv.Run(ctx, &mcp.StdioTransport{}); err != nil {
		log.Fatalf("MCP server: %v", err)
	}
}

// resolveDataDir determines the dataset directory: the -data flag when set,
// otherwise the first data/kaggle directory found walking up from the working
// directory (so the server works when started from the repo root or a
// subdirectory).
func resolveDataDir(flagVal string) (string, error) {
	if flagVal != "" {
		abs, err := filepath.Abs(flagVal)
		if err != nil {
			return "", err
		}
		if err := requireDatasetDir(abs); err != nil {
			return "", err
		}
		return abs, nil
	}
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for i := 0; i < 12; i++ {
		candidate := filepath.Join(dir, "data", "kaggle")
		if err := requireDatasetDir(candidate); err == nil {
			return candidate, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	return "", fmt.Errorf("could not find a data/kaggle directory with the dataset CSVs (started in %s; pass -data DIR)", mustGetwd())
}

func requireDatasetDir(dir string) error {
	for _, f := range []string{
		"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv",
		"Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
		"BR-Football-Dataset.csv", "fifa_data.csv",
	} {
		fi, err := os.Stat(filepath.Join(dir, f))
		if err != nil {
			return err
		}
		if fi.IsDir() {
			return fmt.Errorf("%s is a directory", filepath.Join(dir, f))
		}
	}
	return nil
}

func mustGetwd() string {
	wd, err := os.Getwd()
	if err != nil {
		return "?"
	}
	return wd
}
