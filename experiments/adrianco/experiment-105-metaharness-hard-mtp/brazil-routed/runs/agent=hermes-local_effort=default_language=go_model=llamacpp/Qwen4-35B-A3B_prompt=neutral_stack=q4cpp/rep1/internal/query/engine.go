// Package query implements the query engine behind the MCP server: match
// search, head-to-head records, team statistics, calculated standings,
// player search, and aggregate statistics. Every method returns a structured
// result with a Text() renderer shaped like the answer formats in the
// specification, so MCP tool output is ready for an LLM to relay.
//
// All queries are pure traversals over the in-memory graph/dataset built at
// load time; on the provided datasets (>34k matches, 18k players) every
// query completes in well under the 2s/5s budgets required by the spec.
package query

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/graph"
	"brazilian-soccer-mcp/internal/normalize"
	"fmt"
	"sort"
	"strings"
	"time"
)

// Engine answers queries against a loaded dataset and knowledge graph.
type Engine struct {
	DS *dataset.Dataset
	G  *graph.Graph
}

// NewEngine builds the engine over a loaded dataset.
func NewEngine(ds *dataset.Dataset) *Engine {
	return &Engine{DS: ds, G: graph.New(ds)}
}

// MatchView is a flat, display-ready projection of a Match.
type MatchView struct {
	ID          int
	Date        string // "2019-08-25" or "date unknown"
	HomeTeam    string // canonical display name
	AwayTeam    string
	HomeGoals   int
	AwayGoals   int
	Competition string // competition display name
	Season      int
	Round       string
	Stage       string
	Source      string
	Stadium     string
	AlsoIn      []string
}

// NewMatchView projects a dataset match for display.
func NewMatchView(m dataset.Match) MatchView {
	return MatchView{
		ID:          m.ID,
		Date:        formatMatchDate(m),
		HomeTeam:    normalize.DisplayFor(m.HomeKey),
		AwayTeam:    normalize.DisplayFor(m.AwayKey),
		HomeGoals:   m.HomeGoals,
		AwayGoals:   m.AwayGoals,
		Competition: dataset.CompetitionDisplay[m.Competition],
		Season:      m.Season,
		Round:       m.Round,
		Stage:       m.Stage,
		Source:      m.Source,
		Stadium:     m.Stadium,
		AlsoIn:      m.AlsoIn,
	}
}

func formatMatchDate(m dataset.Match) string {
	if m.Date.IsZero() {
		return "date unknown"
	}
	return m.Date.Format("2006-01-02")
}

// formatMatchLine renders one match in the specification's answer style:
//
//	2019-08-25: Flamengo 2-1 Fluminense (Brasileirão Série A, 2019, round 22) [source]
func formatMatchLine(v MatchView) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s: %s %d-%d %s", v.Date, v.HomeTeam, v.HomeGoals, v.AwayGoals, v.AwayTeam)
	var meta []string
	if v.Competition != "" {
		meta = append(meta, v.Competition)
	}
	if v.Season > 0 {
		meta = append(meta, fmt.Sprintf("%d", v.Season))
	}
	if v.Round != "" {
		meta = append(meta, "round "+v.Round)
	}
	if v.Stage != "" {
		meta = append(meta, v.Stage)
	}
	if len(meta) > 0 {
		fmt.Fprintf(&b, " (%s)", strings.Join(meta, ", "))
	}
	if v.Source != "" {
		fmt.Fprintf(&b, " [%s]", v.Source)
	}
	return b.String()
}

// formatMatchLines renders many matches, one per line.
func formatMatchLines(views []MatchView) string {
	if len(views) == 0 {
		return "(no matches found)"
	}
	var b strings.Builder
	for _, v := range views {
		b.WriteString(formatMatchLine(v))
		b.WriteByte('\n')
	}
	return strings.TrimRight(b.String(), "\n")
}

// ResolutionError describes an unresolvable team/competition/player query
// with candidate suggestions.
type ResolutionError struct {
	Kind       string // "team" | "competition" | "player" | "club"
	Query      string
	Candidates []string
	Suggestion string
}

func (e *ResolutionError) Error() string {
	var b strings.Builder
	fmt.Fprintf(&b, "no %s matched %q", e.Kind, e.Query)
	if len(e.Candidates) > 0 {
		fmt.Fprintf(&b, "; closest matches: %s", strings.Join(e.Candidates, ", "))
	}
	if e.Suggestion != "" {
		fmt.Fprintf(&b, " (%s)", e.Suggestion)
	}
	return b.String()
}

// ResolveTeam maps a free-text team query to a canonical team key.
//
// Resolution order:
//  1. canonicalize the query as a team name; if that key exists, use it
//  2. exact match on folded key/display
//  3. bidirectional substring match (query contained in a team name or vice
//     versa); a unique hit wins, several hits produce an ambiguity error
func (e *Engine) ResolveTeam(q string) (key, display string, err error) {
	q = strings.TrimSpace(q)
	if q == "" {
		return "", "", &ResolutionError{Kind: "team", Query: q, Suggestion: "provide a team name"}
	}
	if k, _ := normalize.NormalizeTeamKey(q); k != "" {
		if _, ok := e.DS.Teams[k]; ok {
			return k, normalize.DisplayFor(k), nil
		}
	}
	folded := normalize.FoldQuery(q)
	// Exact folded match against keys and displays.
	for k, t := range e.DS.Teams {
		if normalize.FoldQuery(k) == folded || normalize.FoldQuery(t.Display) == folded {
			return k, t.Display, nil
		}
	}
	// Substring candidates.
	var candidates []string
	for k, t := range e.DS.Teams {
		fk := normalize.FoldQuery(k)
		fd := normalize.FoldQuery(t.Display)
		if strings.Contains(fk, folded) || strings.Contains(fd, folded) ||
			(len(folded) > 3 && (strings.Contains(folded, fk) || strings.Contains(folded, fd))) {
			candidates = append(candidates, k)
		}
	}
	sort.Strings(candidates)
	switch len(candidates) {
	case 1:
		return candidates[0], e.DS.Teams[candidates[0]].Display, nil
	case 0:
		return "", "", &ResolutionError{Kind: "team", Query: q, Suggestion: "use list_teams to see teams in the dataset"}
	default:
		show := candidates
		if len(show) > 10 {
			show = show[:10]
		}
		return "", "", &ResolutionError{Kind: "team", Query: q, Candidates: show, Suggestion: "be more specific"}
	}
}

// ResolveCompetition maps a free-text competition query to a competition ID.
func (e *Engine) ResolveCompetition(q string) (string, error) {
	q = strings.TrimSpace(q)
	if q == "" {
		return "", nil
	}
	folded := normalize.FoldQuery(q)
	dashed := strings.ReplaceAll(folded, " ", "-")
	ids := make([]string, 0, len(e.DS.Competitions))
	for id := range e.DS.Competitions {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	// 1. exact ID (with dash normalization).
	for _, id := range ids {
		if id == folded || id == dashed {
			return id, nil
		}
	}
	// 2. exact display match.
	for _, id := range ids {
		if normalize.FoldQuery(e.DS.Competitions[id].Display) == folded {
			return id, nil
		}
	}
	// 3. unique substring.
	var candidates []string
	for _, id := range ids {
		c := e.DS.Competitions[id]
		if strings.Contains(normalize.FoldQuery(id), folded) ||
			strings.Contains(normalize.FoldQuery(c.Display), folded) {
			candidates = append(candidates, id)
		}
	}
	switch len(candidates) {
	case 1:
		return candidates[0], nil
	case 0:
		return "", &ResolutionError{Kind: "competition", Query: q, Candidates: ids, Suggestion: "use list_competitions"}
	default:
		return "", &ResolutionError{Kind: "competition", Query: q, Candidates: candidates, Suggestion: "be more specific"}
	}
}

// parseDateFilter parses one side of a date range, returning zero time and
// an error when unparseable.
func parseDateFilter(s string) (time.Time, error) {
	s = strings.TrimSpace(s)
	if s == "" {
		return time.Time{}, nil
	}
	t, valid := normalize.ParseDate(s)
	if !valid {
		return time.Time{}, fmt.Errorf("invalid date %q (use YYYY-MM-DD or DD/MM/YYYY)", s)
	}
	return t, nil
}

// pct formats a rate as a percentage with one decimal.
func pct(numerator, denominator int) string {
	if denominator == 0 {
		return "0.0%"
	}
	return fmt.Sprintf("%.1f%%", 100*float64(numerator)/float64(denominator))
}

// Record accumulates win/draw/loss and goal counts for one team perspective.
type Record struct {
	Matches      int
	Wins         int
	Draws        int
	Losses       int
	GoalsFor     int
	GoalsAgainst int
}

// WinRate returns the win percentage.
func (r Record) WinRate() float64 {
	if r.Matches == 0 {
		return 0
	}
	return 100 * float64(r.Wins) / float64(r.Matches)
}

// add incorporates one match from the perspective team's point of view.
func (r *Record) add(teamKey string, m dataset.Match) {
	r.Matches++
	var gf, ga int
	if m.HomeKey == teamKey {
		gf, ga = m.HomeGoals, m.AwayGoals
	} else {
		gf, ga = m.AwayGoals, m.HomeGoals
	}
	r.GoalsFor += gf
	r.GoalsAgainst += ga
	switch {
	case gf > ga:
		r.Wins++
	case gf == ga:
		r.Draws++
	default:
		r.Losses++
	}
}

// format renders "19 matches: 11W 5D 3L, 28 goals for, 15 against (57.9% win rate)".
func (r Record) format() string {
	return fmt.Sprintf("%d matches: %dW %dD %dL, %d goals for, %d against (%.1f%% win rate)",
		r.Matches, r.Wins, r.Draws, r.Losses, r.GoalsFor, r.GoalsAgainst, r.WinRate())
}
