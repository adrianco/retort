// Package mcpserver exposes the Brazilian soccer data as MCP tools using
// the official Model Context Protocol Go SDK. The server speaks MCP over
// stdio (newline-delimited JSON-RPC 2.0) and is designed to be connected to
// an LLM client (Claude Desktop, an agent harness, the MCP inspector, ...).
package mcpserver

import (
	"github.com/modelcontextprotocol/go-sdk/mcp"

	"brazilian-soccer-mcp/internal/query"
	"brazilian-soccer-mcp/internal/store"
)

// Server identity reported during the MCP handshake.
const (
	ServerName    = "brazilian-soccer-mcp"
	ServerVersion = "1.0.0"
)

const instructions = `Brazilian Soccer Knowledge Server.

Answers questions about Brazilian football using six pre-loaded Kaggle datasets
(~24,000 matches from 2003-2023 and 18,207 FIFA players):

- Brasileirão Série A: Brasileirao_Matches.csv (2012-2022) and the historical
  novo_campeonato_brasileiro.csv (2003-2019) — independent datasets that record
  overlapping seasons DIFFERENTLY; every match is tagged with its source file.
- Copa do Brasil: Brazilian_Cup_Matches.csv (2012-2021), rounds numbered 1-8
  (deepest round = final phase).
- Copa Libertadores: Libertadores_Matches.csv (2013-2022), with stages.
- BR-Football-Dataset.csv: extended stats (corners, shots, attacks) for
  Série A/B/C and Copa do Brasil, 2014-2023.
- fifa_data.csv: FIFA player ratings for 18,207 players. NOTE: its club
  coverage is a subset — some Brazilian clubs (Flamengo, Palmeiras, São Paulo,
  Corinthians) have no player entries.

Tool guide:
- dataset_info: what is loaded and its caveats (start here).
- list_competitions / list_teams / list_rivalries: discovery.
- search_matches: find matches by team, competition, season, date range.
- head_to_head: two-team comparison with W/D/L summary.
- team_stats: a team's record, home/away split, per-competition/season breakdown.
- league_standings: computed league tables ("Who won the 2019 Brasileirão?").
- cup_summary: knockout rounds/stages and finals ("2018 Copa Libertadores").
- competition_stats / compare_seasons: aggregates and season comparisons.
- derby_matches: matches between traditional rivals (Fla-Flu, Grenal, ...).
- search_players / player_details / club_profile: FIFA player queries;
  club_profile joins player and match data for one club.

Team names are normalised automatically: "Palmeiras-SP", "Palmeiras" and
"Palmeiras - SP" all match; "São Paulo" matches "Sao Paulo"; "Atletico-MG"
matches "Atlético Mineiro". Queries with a state qualifier ("Botafogo RJ")
prefer state-qualified records. Some rows have missing scores ("NA"/"-"):
they are listed but excluded from goal statistics. Top scorers cannot be
computed (no goalscorer data). All queries run from memory and return quickly.`

// New builds the MCP server over a loaded store.
func New(st *store.Store) *mcp.Server {
	eng := query.New(st)
	s := mcp.NewServer(
		&mcp.Implementation{Name: ServerName, Version: ServerVersion},
		&mcp.ServerOptions{Instructions: instructions},
	)
	registerTools(s, eng)
	return s
}
