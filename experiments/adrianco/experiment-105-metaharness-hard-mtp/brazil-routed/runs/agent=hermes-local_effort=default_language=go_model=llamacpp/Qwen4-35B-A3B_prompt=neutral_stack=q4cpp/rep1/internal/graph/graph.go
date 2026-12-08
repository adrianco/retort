// Package graph builds an in-memory knowledge graph over the loaded
// dataset: Team, Player, Match, Competition and Season nodes connected by
// typed edges (HOME_TEAM, AWAY_TEAM, IN_COMPETITION, IN_SEASON, PLAYS_FOR,
// PLAYED_AGAINST). The query layer traverses these adjacency lists; the
// summary supports the graph_summary MCP tool and demonstrates that the
// server presents the data as a knowledge graph, per the specification.
//
// The graph is built once at load time and is read-only afterwards, which
// keeps every MCP tool call a pure traversal (sub-millisecond on the
// provided datasets).
package graph

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/normalize"
	"sort"
)

// Node and edge type labels.
const (
	NodeTeam        = "Team"
	NodePlayer      = "Player"
	NodeMatch       = "Match"
	NodeCompetition = "Competition"
	NodeSeason      = "Season"

	EdgeHomeTeam      = "HOME_TEAM"
	EdgeAwayTeam      = "AWAY_TEAM"
	EdgeInCompetition = "IN_COMPETITION"
	EdgeInSeason      = "IN_SEASON"
	EdgePlaysFor      = "PLAYS_FOR"
	EdgePlayedAgainst = "PLAYED_AGAINST"
)

// DerbyPair describes a traditional rivalry between two canonical team keys.
type DerbyPair struct {
	A    string
	B    string
	Name string
	Note string
}

// DerbyPairs lists the traditional rivalries present in the dataset that the
// server can filter for ("show me all derbies in 2023"). The list is
// deliberately conservative: only rivalries whose canonical keys appear in
// the loaded match data are included.
var DerbyPairs = []DerbyPair{
	{A: "flamengo", B: "fluminense", Name: "Fla-Flu", Note: "Clássico dos Milhões, Rio de Janeiro"},
	{A: "gremio", B: "internacional", Name: "Grenal", Note: "Grêmio x Internacional, Porto Alegre"},
	{A: "atletico-mg", B: "cruzeiro", Name: "Clássico Mineiro", Note: "Atlético-MG x Cruzeiro, Belo Horizonte"},
}

// derbySet allows O(1) derby lookups for an unordered team pair.
var derbySet = map[[2]string]DerbyPair{}

func init() {
	for _, d := range DerbyPairs {
		derbySet[[2]string{d.A, d.B}] = d
		derbySet[[2]string{d.B, d.A}] = d
	}
}

// IsDerby reports whether the two canonical team keys form a traditional
// rivalry, returning the pair description when it does.
func IsDerby(keyA, keyB string) (DerbyPair, bool) {
	d, ok := derbySet[[2]string{keyA, keyB}]
	return d, ok
}

// Graph is the read-only knowledge graph over a *dataset.Dataset.
type Graph struct {
	DS *dataset.Dataset

	// Adjacency: team key -> match IDs the team appears in.
	TeamMatches map[string][]int
	// Adjacency: canonical club key -> player indices.
	ClubPlayers map[string][]int
	// Adjacency: match ID -> opponent team keys (both directions merged).
	MatchOpponents map[int][]string
	// Player clubs that could not be mapped to a canonical key.
	UnmappedClubs map[string]int

	nodeCounts map[string]int
	edgeCounts map[string]int
}

// New builds the graph from a loaded dataset.
func New(ds *dataset.Dataset) *Graph {
	g := &Graph{
		DS:             ds,
		TeamMatches:    map[string][]int{},
		ClubPlayers:    map[string][]int{},
		MatchOpponents: map[int][]string{},
		UnmappedClubs:  map[string]int{},
		nodeCounts:     map[string]int{},
		edgeCounts:     map[string]int{},
	}

	g.nodeCounts[NodeTeam] = len(ds.Teams)
	g.nodeCounts[NodePlayer] = len(ds.Players)
	g.nodeCounts[NodeMatch] = len(ds.Matches)
	g.nodeCounts[NodeCompetition] = len(ds.Competitions)

	seasonNodes := map[string]bool{}
	for _, m := range ds.Matches {
		g.TeamMatches[m.HomeKey] = append(g.TeamMatches[m.HomeKey], m.ID)
		g.TeamMatches[m.AwayKey] = append(g.TeamMatches[m.AwayKey], m.ID)
		g.MatchOpponents[m.ID] = []string{m.AwayKey, m.HomeKey}
		g.edgeCounts[EdgeHomeTeam]++
		g.edgeCounts[EdgeAwayTeam]++
		g.edgeCounts[EdgeInCompetition]++
		g.edgeCounts[EdgePlayedAgainst] += 2

		sk := dataset.SeasonKey(m.Competition, m.Season)
		if !seasonNodes[sk] {
			seasonNodes[sk] = true
			g.nodeCounts[NodeSeason]++
		}
		g.edgeCounts[EdgeInSeason]++
	}

	for i, p := range ds.Players {
		if p.ClubKey == "" {
			if p.Club != "" {
				g.UnmappedClubs[p.Club]++
			}
			continue
		}
		g.ClubPlayers[p.ClubKey] = append(g.ClubPlayers[p.ClubKey], i)
		g.edgeCounts[EdgePlaysFor]++
	}

	return g
}

// Summary describes the graph size by node and edge type.
type Summary struct {
	Nodes map[string]int `json:"nodes"`
	Edges map[string]int `json:"edges"`
}

// Summary returns node/edge counts by type.
func (g *Graph) Summary() Summary {
	nodes := make(map[string]int, len(g.nodeCounts))
	for k, v := range g.nodeCounts {
		nodes[k] = v
	}
	edges := make(map[string]int, len(g.edgeCounts))
	for k, v := range g.edgeCounts {
		edges[k] = v
	}
	return Summary{Nodes: nodes, Edges: edges}
}

// MatchesOf returns the match IDs a team appears in (home or away).
func (g *Graph) MatchesOf(teamKey string) []int {
	return g.TeamMatches[teamKey]
}

// PlayersOfClub returns the player indices whose canonical club is teamKey.
func (g *Graph) PlayersOfClub(teamKey string) []int {
	return g.ClubPlayers[teamKey]
}

// TeamKeysWithPlayers returns club keys that have at least one player,
// sorted by player count descending.
func (g *Graph) TeamKeysWithPlayers() []string {
	keys := make([]string, 0, len(g.ClubPlayers))
	for k := range g.ClubPlayers {
		keys = append(keys, k)
	}
	sort.Slice(keys, func(i, j int) bool {
		if len(g.ClubPlayers[keys[i]]) != len(g.ClubPlayers[keys[j]]) {
			return len(g.ClubPlayers[keys[i]]) > len(g.ClubPlayers[keys[j]])
		}
		return keys[i] < keys[j]
	})
	return keys
}

// NormalizeClubKey exposes team-key normalization for the query layer
// (used when resolving a club mentioned in a player query).
func NormalizeClubKey(raw string) string {
	key, _ := normalize.NormalizeTeamKey(raw)
	return key
}
