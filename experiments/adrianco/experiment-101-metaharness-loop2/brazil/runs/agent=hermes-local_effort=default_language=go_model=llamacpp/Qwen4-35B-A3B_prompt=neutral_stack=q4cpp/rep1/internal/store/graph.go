package store

import (
	"fmt"
	"sort"
	"strings"
	"time"
)

// Node and edge types of the knowledge graph.
const (
	NodeTeam        = "team"
	NodeCompetition = "competition"
	NodePlayer      = "player"
	NodeClub        = "club" // FIFA-only club with no match data

	RelPlaysIn  = "PLAYS_IN"  // team -> competition
	RelFaced    = "FACED"     // team <-> team (opponent)
	RelPlaysFor = "PLAYS_FOR" // player -> club/team
)

// GraphNode is an entity in the knowledge graph.
type GraphNode struct {
	ID    string            // "team:flamengo", "comp:Brasileirão", "player:190871"
	Type  string            // team | competition | player | club
	Label string            // display name
	Props map[string]string // type-specific properties
}

// GraphEdge is a typed, weighted relation between two nodes.
type GraphEdge struct {
	From     string
	To       string
	Relation string
	Weight   int // e.g. number of matches between two teams
}

// Graph is the in-memory knowledge graph built from the datasets: teams,
// competitions and players as nodes; PLAYS_IN (team→competition, weighted by
// match count), FACED (team↔team, weighted by meetings) and PLAYS_FOR
// (player→club) as edges.
type Graph struct {
	nodes  map[string]*GraphNode
	edges  []*GraphEdge
	outAdj map[string][]*GraphEdge
	inAdj  map[string][]*GraphEdge
}

func (g *Graph) addNode(n *GraphNode) {
	if _, ok := g.nodes[n.ID]; !ok {
		g.nodes[n.ID] = n
	}
}

func (g *Graph) addEdge(from, to, relation string, weight int) {
	e := &GraphEdge{From: from, To: to, Relation: relation, Weight: weight}
	g.edges = append(g.edges, e)
	g.outAdj[from] = append(g.outAdj[from], e)
	g.inAdj[to] = append(g.inAdj[to], e)
}

// Node returns a node by ID.
func (g *Graph) Node(id string) (*GraphNode, bool) {
	n, ok := g.nodes[id]
	return n, ok
}

// Nodes returns all nodes.
func (g *Graph) Nodes() []*GraphNode {
	out := make([]*GraphNode, 0, len(g.nodes))
	for _, n := range g.nodes {
		out = append(out, n)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

// Edges returns all edges.
func (g *Graph) Edges() []*GraphEdge { return g.edges }

// NodeCount / EdgeCount report graph size.
func (g *Graph) NodeCount() int { return len(g.nodes) }
func (g *Graph) EdgeCount() int { return len(g.edges) }

// Neighbors returns edges incident to a node (in either direction) plus the
// nodes on the other end.
func (g *Graph) Neighbors(id string) ([]*GraphEdge, []*GraphNode) {
	var edges []*GraphEdge
	seen := make(map[string]bool)
	var nodes []*GraphNode
	for _, e := range g.outAdj[id] {
		edges = append(edges, e)
		if !seen[e.To] {
			seen[e.To] = true
			if n, ok := g.nodes[e.To]; ok {
				nodes = append(nodes, n)
			}
		}
	}
	for _, e := range g.inAdj[id] {
		edges = append(edges, e)
		if !seen[e.From] {
			seen[e.From] = true
			if n, ok := g.nodes[e.From]; ok {
				nodes = append(nodes, n)
			}
		}
	}
	return edges, nodes
}

// InEdges returns edges pointing at a node.
func (g *Graph) InEdges(id string) []*GraphEdge { return g.inAdj[id] }

// OutEdges returns edges leaving a node.
func (g *Graph) OutEdges(id string) []*GraphEdge { return g.outAdj[id] }

// buildGraph constructs the knowledge graph from a loaded store.
func buildGraph(s *Store) *Graph {
	g := &Graph{
		nodes:  make(map[string]*GraphNode),
		outAdj: make(map[string][]*GraphEdge),
		inAdj:  make(map[string][]*GraphEdge),
	}

	// Competition nodes.
	for comp, idxs := range s.compMatches {
		seasons := make(map[int]bool)
		for _, i := range idxs {
			if s.Matches[i].Season > 0 {
				seasons[s.Matches[i].Season] = true
			}
		}
		seasonList := make([]int, 0, len(seasons))
		for y := range seasons {
			seasonList = append(seasonList, y)
		}
		sort.Ints(seasonList)
		seasonStr := ""
		if len(seasonList) > 0 {
			seasonStr = fmt.Sprint(seasonList[0])
			if len(seasonList) > 1 {
				seasonStr += "-" + fmt.Sprint(seasonList[len(seasonList)-1])
			}
		}
		g.addNode(&GraphNode{
			ID:    "comp:" + comp,
			Type:  NodeCompetition,
			Label: comp,
			Props: map[string]string{"matches": fmt.Sprint(len(idxs)), "seasons": seasonStr},
		})
	}

	// Team nodes + PLAYS_IN edges (team -> competition, weighted).
	type pcKey struct{ team, comp string }
	pcCounts := make(map[pcKey]int)
	for team, idxs := range s.teamMatches {
		g.addNode(&GraphNode{
			ID:    "team:" + team,
			Type:  NodeTeam,
			Label: s.DisplayTeam(team),
			Props: map[string]string{"matches": fmt.Sprint(len(idxs))},
		})
		for _, i := range idxs {
			m := &s.Matches[i]
			pcCounts[pcKey{team, m.Competition}]++
		}
	}
	for k, n := range pcCounts {
		g.addEdge("team:"+k.team, "comp:"+k.comp, RelPlaysIn, n)
	}

	// FACED edges (team <-> team, weighted by meetings). Both directions get
	// an edge so traversal works from either side.
	type pairKey struct{ a, b string }
	faceCounts := make(map[pairKey]int)
	for _, m := range s.Matches {
		if m.HomeTeam == "" || m.AwayTeam == "" || m.HomeTeam == m.AwayTeam {
			continue
		}
		a, b := m.HomeTeam, m.AwayTeam
		if a > b {
			a, b = b, a
		}
		faceCounts[pairKey{a, b}]++
	}
	for k, n := range faceCounts {
		g.addEdge("team:"+k.a, "team:"+k.b, RelFaced, n)
		g.addEdge("team:"+k.b, "team:"+k.a, RelFaced, n)
	}

	// Player nodes + PLAYS_FOR edges.
	for i := range s.players {
		p := &s.players[i]
		id := fmt.Sprintf("player:%d", p.ID)
		clubID := ""
		if p.ClubCanonical != "" {
			if _, ok := s.teamMatches[p.ClubCanonical]; ok {
				clubID = "team:" + p.ClubCanonical
			} else {
				clubID = "club:" + p.ClubCanonical
				g.addNode(&GraphNode{
					ID:    clubID,
					Type:  NodeClub,
					Label: p.Club,
					Props: map[string]string{},
				})
			}
		}
		g.addNode(&GraphNode{
			ID:    id,
			Type:  NodePlayer,
			Label: p.Name,
			Props: map[string]string{
				"nationality": p.Nationality,
				"overall":     fmt.Sprint(p.Overall),
				"potential":   fmt.Sprint(p.Potential),
				"position":    p.Position,
				"club":        p.Club,
				"age":         fmt.Sprint(p.Age),
			},
		})
		if clubID != "" {
			g.addEdge(id, clubID, RelPlaysFor, 1)
		}
	}
	return g
}

// ResolveEntity finds a graph node for a user query: first a team, then a
// player (by ID, then by name substring).
func (s *Store) ResolveEntity(query string) (*GraphNode, error) {
	q := strings.TrimSpace(query)
	if q == "" {
		return nil, fmt.Errorf("empty entity query")
	}
	// Team?
	if canon, _, err := s.ResolveTeam(q); err == nil {
		if id := "team:" + canon; s.graph.NodeExists(id) {
			n, _ := s.graph.Node(id)
			return n, nil
		}
	}
	// Player by numeric ID?
	if n, ok := s.playerByNumericID(q); ok {
		return n, nil
	}
	// Player by name substring (prefer exact).
	var best *GraphNode
	qLower := strings.ToLower(q)
	for _, node := range s.graph.Nodes() {
		if node.Type != NodePlayer {
			continue
		}
		if strings.EqualFold(node.Label, q) {
			return node, nil
		}
		if best == nil && strings.Contains(strings.ToLower(node.Label), qLower) {
			best = node
		}
	}
	if best != nil {
		return best, nil
	}
	return nil, fmt.Errorf("no team or player matching %q", query)
}

func (s *Store) playerByNumericID(q string) (*GraphNode, bool) {
	id := 0
	for _, r := range q {
		if r < '0' || r > '9' {
			return nil, false
		}
		id = id*10 + int(r-'0')
	}
	p, ok := s.playerByID[id]
	if !ok {
		return nil, false
	}
	node, ok := s.graph.Node(fmt.Sprintf("player:%d", p.ID))
	return node, ok
}

// NodeExists reports whether a node ID is in the graph.
func (g *Graph) NodeExists(id string) bool {
	_, ok := g.nodes[id]
	return ok
}

// Graph returns the knowledge graph.
func (s *Store) Graph() *Graph { return s.graph }

// ParseDate parses a date string in any of the dataset formats (exported for
// the MCP layer's argument parsing).
func ParseDate(s string) (time.Time, bool) { return parseFlexibleDate(s) }

// OpponentInfo is a team together with the number of meetings.
type OpponentInfo struct {
	Team      string // display name
	Canonical string
	Matches   int
}

// TopOpponents returns the most frequent opponents of a canonical team.
func (s *Store) TopOpponents(teamCanon string, n int) []OpponentInfo {
	counts := make(map[string]int)
	for _, i := range s.teamMatches[teamCanon] {
		m := &s.Matches[i]
		opp := ""
		switch {
		case m.HomeTeam == teamCanon:
			opp = m.AwayTeam
		case m.AwayTeam == teamCanon:
			opp = m.HomeTeam
		}
		if opp != "" && opp != teamCanon {
			counts[opp]++
		}
	}
	out := make([]OpponentInfo, 0, len(counts))
	for canon, cnt := range counts {
		out = append(out, OpponentInfo{Team: s.DisplayTeam(canon), Canonical: canon, Matches: cnt})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Matches != out[j].Matches {
			return out[i].Matches > out[j].Matches
		}
		return out[i].Team < out[j].Team
	})
	if n > 0 && len(out) > n {
		out = out[:n]
	}
	return out
}
