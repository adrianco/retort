// Package query implements the question-answering layer on top of the
// in-memory store: match search, head-to-head records, team statistics,
// league standings, cup summaries, competition analytics, derby detection
// and player queries.
//
// All queries run against in-memory indexes, so they complete in well under
// the latency budgets required by the specification.
package query

import (
	"sort"
	"strconv"
	"strings"
	"time"

	"brazilian-soccer-mcp/internal/store"
	"brazilian-soccer-mcp/internal/textutil"
)

// Engine answers queries against a loaded store.
type Engine struct {
	s *store.Store
}

// New builds a query engine over a store.
func New(s *store.Store) *Engine { return &Engine{s: s} }

// Store exposes the underlying store (used by the MCP layer for metadata).
func (e *Engine) Store() *store.Store { return e.s }

// ---------------------------------------------------------------------------
// Team resolution
// ---------------------------------------------------------------------------

// TeamResolution is the outcome of resolving a team query string against the
// normalized team index.
type TeamResolution struct {
	Query       string
	Keys        textutil.TeamKeys
	MatchIDs    []int
	Found       bool
	Suggestions []string // similar canonical team names when nothing matched
}

// ResolveTeam maps a free-form team name ("Palmeiras-SP", "Sao Paulo",
// "Atletico Mineiro") to the matches involving that club. Queries carrying a
// state qualifier prefer state-qualified keys, so "Botafogo RJ" does not pick
// up Botafogo-SP records.
func (e *Engine) ResolveTeam(name string) TeamResolution {
	res := TeamResolution{Query: name, Keys: textutil.NormalizeTeam(name)}
	var ids []int
	seen := map[int]bool{}
	add := func(list []int) {
		for _, id := range list {
			if !seen[id] {
				seen[id] = true
				ids = append(ids, id)
			}
		}
	}
	if res.Keys.State != "" {
		for _, k := range res.Keys.Specific() {
			add(e.s.MatchesForKey(k))
		}
	}
	if len(ids) == 0 {
		for _, k := range res.Keys.Keys {
			add(e.s.MatchesForKey(k))
		}
	}
	if len(ids) == 0 && len(res.Keys.Base) >= 3 {
		// Prefix fallback for partial names ("Atl" → nothing; "Gremi" → gremio).
		e.s.ForEachTeamKey(func(k string, list []int) {
			if strings.HasPrefix(k, res.Keys.Base) {
				add(list)
			}
		})
	}
	res.MatchIDs = ids
	res.Found = len(ids) > 0
	if !res.Found {
		res.Suggestions = e.suggestTeams(res.Keys.Base)
	}
	return res
}

func (e *Engine) suggestTeams(base string) []string {
	var out []string
	for _, t := range e.s.TeamDirectory() {
		if strings.HasPrefix(t.Base, base) || strings.Contains(t.Base, base) {
			out = append(out, t.DisplayName)
			if len(out) == 8 {
				break
			}
		}
	}
	return out
}

// ---------------------------------------------------------------------------
// Filtering
// ---------------------------------------------------------------------------

// MatchFilter narrows a set of candidate match IDs.
type MatchFilter struct {
	Competition string // canonical competition ID, "" = any
	Season      int    // 0 = any
	Source      string // source file name substring, "" = any
	Round       string // round/stage match ("" = any); "final" is resolved by callers
	HasDateFrom bool
	DateFrom    time.Time
	HasDateTo   bool
	DateTo      time.Time
	HomeKeys    []string // home team must match one of these keys
	AwayKeys    []string // away team must match one of these keys
	PairA       textutil.TeamKeys
	PairB       textutil.TeamKeys // when both set: match must be A vs B either way
}

func (e *Engine) applyFilter(ids []int, f MatchFilter) []int {
	out := ids[:0:0]
	for _, id := range ids {
		m := &e.s.Matches[id]
		if f.Competition != "" && m.Competition != f.Competition {
			continue
		}
		if f.Season > 0 && m.Season != f.Season {
			continue
		}
		if f.Source != "" && !strings.Contains(strings.ToLower(m.Source), strings.ToLower(f.Source)) {
			continue
		}
		if f.Round != "" && !strings.EqualFold(m.Round, f.Round) && !strings.EqualFold(m.Stage, f.Round) {
			continue
		}
		if f.HasDateFrom {
			if m.Date.IsZero() || m.Date.Before(f.DateFrom) {
				continue
			}
		}
		if f.HasDateTo {
			if m.Date.IsZero() || m.Date.After(f.DateTo.AddDate(0, 0, 1)) {
				continue
			}
		}
		if len(f.HomeKeys) > 0 && !textutil.KeysIntersect(m.HomeKeys, f.HomeKeys) {
			continue
		}
		if len(f.AwayKeys) > 0 && !textutil.KeysIntersect(m.AwayKeys, f.AwayKeys) {
			continue
		}
		if len(f.PairA.Keys) > 0 && len(f.PairB.Keys) > 0 {
			if pairSide(m, f.PairA, f.PairB) == 0 {
				continue
			}
		}
		out = append(out, id)
	}
	return out
}

// pairSide reports whether a match is between the two queried teams:
// 1 when the home side matches A, 2 when the home side matches B, 0 otherwise.
func pairSide(m *store.Match, a, b textutil.TeamKeys) int {
	homeA := textutil.KeysIntersect(m.HomeKeys, a.Keys)
	awayA := textutil.KeysIntersect(m.AwayKeys, a.Keys)
	homeB := textutil.KeysIntersect(m.HomeKeys, b.Keys)
	awayB := textutil.KeysIntersect(m.AwayKeys, b.Keys)
	switch {
	case homeA && awayB:
		return 1
	case awayA && homeB:
		return 2
	case homeA && awayA: // queried the same team twice
		return 1
	case homeB && awayB:
		return 2
	}
	return 0
}

// sortMatchesDesc orders matches most recent first (zero dates last).
func (e *Engine) sortMatchesDesc(ids []int) {
	sort.SliceStable(ids, func(i, j int) bool {
		mi, mj := &e.s.Matches[ids[i]], &e.s.Matches[ids[j]]
		if mi.Date.IsZero() != mj.Date.IsZero() {
			return !mi.Date.IsZero()
		}
		if !mi.Date.IsZero() && !mi.Date.Equal(mj.Date) {
			return mi.Date.After(mj.Date)
		}
		return ids[i] > ids[j]
	})
}

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

// MatchView is the presentation form of a match returned by tools.
type MatchView struct {
	ID                 int             `json:"id"`
	Date               string          `json:"date"`
	Season             int             `json:"season,omitempty"`
	Competition        string          `json:"competition"`
	CompetitionDisplay string          `json:"competition_display"`
	HomeTeam           string          `json:"home_team"`
	AwayTeam           string          `json:"away_team"`
	HomeGoals          int             `json:"home_goals"`
	AwayGoals          int             `json:"away_goals"`
	Score              string          `json:"score"`
	GoalsValid         bool            `json:"goals_valid"`
	Round              string          `json:"round,omitempty"`
	Stage              string          `json:"stage,omitempty"`
	Venue              string          `json:"venue,omitempty"`
	Source             string          `json:"source"`
	Derby              string          `json:"derby,omitempty"`
	Note               string          `json:"note,omitempty"`
	Stats              *MatchStatsView `json:"stats,omitempty"`
}

// MatchStatsView exposes the BR-Football extended statistics.
type MatchStatsView struct {
	HomeCorners  int    `json:"home_corners"`
	AwayCorners  int    `json:"away_corners"`
	HomeShots    int    `json:"home_shots"`
	AwayShots    int    `json:"away_shots"`
	HomeAttacks  int    `json:"home_attacks"`
	AwayAttacks  int    `json:"away_attacks"`
	TotalCorners int    `json:"total_corners"`
	HTResult     string `json:"ht_result,omitempty"`
	ATResult     string `json:"at_result,omitempty"`
	Kickoff      string `json:"kickoff,omitempty"`
}

// MatchViewFor converts a stored match to its view, filling in the date
// string, score string, competition display name and derby label.
func (e *Engine) MatchViewFor(id int) MatchView {
	m := &e.s.Matches[id]
	v := MatchView{
		ID:                 m.ID,
		Date:               textutil.FormatDate(m.Date, m.DateRaw),
		Season:             m.Season,
		Competition:        m.Competition,
		CompetitionDisplay: displayCompetition(m.Competition),
		HomeTeam:           m.HomeTeam,
		AwayTeam:           m.AwayTeam,
		HomeGoals:          m.HomeGoals,
		AwayGoals:          m.AwayGoals,
		Score:              scoreString(m),
		GoalsValid:         m.GoalsValid,
		Round:              m.Round,
		Stage:              m.Stage,
		Venue:              m.Venue,
		Source:             m.Source,
		Derby:              e.rivalryFor(m.HomeBase, m.AwayBase),
		Note:               m.Note,
	}
	if m.Stats != nil {
		v.Stats = &MatchStatsView{
			HomeCorners: m.Stats.HomeCorners, AwayCorners: m.Stats.AwayCorners,
			HomeShots: m.Stats.HomeShots, AwayShots: m.Stats.AwayShots,
			HomeAttacks: m.Stats.HomeAttacks, AwayAttacks: m.Stats.AwayAttacks,
			TotalCorners: m.Stats.TotalCorners,
			HTResult:     m.Stats.HTResult, ATResult: m.Stats.ATResult, Kickoff: m.Stats.Kickoff,
		}
	}
	return v
}

func scoreString(m *store.Match) string {
	if !m.GoalsValid {
		return "?"
	}
	return strconv.Itoa(m.HomeGoals) + "-" + strconv.Itoa(m.AwayGoals)
}

func displayCompetition(comp string) string {
	if d, ok := store.CompetitionDisplay[comp]; ok {
		return d
	}
	return comp
}

// teamDisplayName returns the corpus display name for a base key, falling
// back to the key itself.
func (e *Engine) teamDisplayName(base string) string {
	if t := e.s.TeamInfo(base); t != nil && t.DisplayName != "" {
		return t.DisplayName
	}
	return base
}
