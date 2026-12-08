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

// MatchFilter describes the criteria for SearchMatches. Zero values mean
// "no filter" except Limit, which defaults to 50 when unset.
type MatchFilter struct {
	Team        string // any side
	HomeTeam    string // home side only
	AwayTeam    string // away side only
	Competition string // resolved via ResolveCompetition
	Season      int    // 0 = any
	DateFrom    string // YYYY-MM-DD or DD/MM/YYYY
	DateTo      string
	Round       string // league/cup round (Copa do Brasil final = "8")
	Stage       string // Libertadores stage
	DerbyOnly   bool   // only traditional-rivalry fixtures
	Order       string // "asc" (default, chronological) or "desc"
	Limit       int    // default 50, max 1000
}

// MatchSearchResult is the outcome of a match search.
type MatchSearchResult struct {
	Total       int // matches matching all filters (before limit)
	Shown       int
	Matches     []MatchView
	Description string // human-readable description of the applied filters
}

// Text renders the specification-style answer.
func (r MatchSearchResult) Text() string {
	var b strings.Builder
	b.WriteString(r.Description)
	b.WriteString("\n\n")
	b.WriteString(formatMatchLines(r.Matches))
	b.WriteString("\n")
	if r.Total > r.Shown {
		fmt.Fprintf(&b, "\n... (%d more matches in dataset; raise limit to see them)", r.Total-r.Shown)
	}
	return b.String()
}

// SearchMatches finds matches matching the filter criteria across all five
// match files (deduplicated). Team queries are resolved to canonical keys,
// so "Palmeiras", "Palmeiras-SP" and "Palmeiras - SP" all find the same club.
func (e *Engine) SearchMatches(f MatchFilter) (MatchSearchResult, error) {
	var res MatchSearchResult

	// Resolve team filters.
	var teamKey, homeKey, awayKey string
	if strings.TrimSpace(f.Team) != "" {
		k, _, err := e.ResolveTeam(f.Team)
		if err != nil {
			return res, err
		}
		teamKey = k
	}
	if strings.TrimSpace(f.HomeTeam) != "" {
		k, _, err := e.ResolveTeam(f.HomeTeam)
		if err != nil {
			return res, err
		}
		homeKey = k
	}
	if strings.TrimSpace(f.AwayTeam) != "" {
		k, _, err := e.ResolveTeam(f.AwayTeam)
		if err != nil {
			return res, err
		}
		awayKey = k
	}

	compID := ""
	if strings.TrimSpace(f.Competition) != "" {
		id, err := e.ResolveCompetition(f.Competition)
		if err != nil {
			return res, err
		}
		compID = id
	}

	from, err := parseDateFilter(f.DateFrom)
	if err != nil {
		return res, err
	}
	to, err := parseDateFilter(f.DateTo)
	if err != nil {
		return res, err
	}
	roundFilter := normalize.FoldQuery(f.Round)
	stageFilter := normalize.FoldQuery(f.Stage)

	// Candidate set: narrowest index available.
	var candidates []dataset.Match
	switch {
	case teamKey != "":
		for _, id := range e.G.MatchesOf(teamKey) {
			candidates = append(candidates, e.DS.Matches[id])
		}
	case compID != "" && f.Season > 0:
		for _, id := range e.DS.ByCompetitionSeason[dataset.SeasonKey(compID, f.Season)] {
			candidates = append(candidates, e.DS.Matches[id])
		}
	default:
		candidates = e.DS.Matches
	}

	for _, m := range candidates {
		if teamKey != "" && m.HomeKey != teamKey && m.AwayKey != teamKey {
			continue
		}
		if homeKey != "" && m.HomeKey != homeKey {
			continue
		}
		if awayKey != "" && m.AwayKey != awayKey {
			continue
		}
		if compID != "" && m.Competition != compID {
			continue
		}
		if f.Season > 0 && m.Season != f.Season {
			continue
		}
		if !from.IsZero() && (m.Date.IsZero() || m.Date.Before(from)) {
			continue
		}
		if !to.IsZero() && (m.Date.IsZero() || m.Date.After(endOfDay(to))) {
			continue
		}
		if roundFilter != "" && normalize.FoldQuery(m.Round) != roundFilter {
			continue
		}
		if stageFilter != "" && normalize.FoldQuery(m.Stage) != stageFilter {
			continue
		}
		if f.DerbyOnly {
			if _, ok := graph.IsDerby(m.HomeKey, m.AwayKey); !ok {
				continue
			}
		}
		res.Total++
		res.Matches = append(res.Matches, NewMatchView(m))
	}

	// Sort chronologically; unknown dates last.
	sort.SliceStable(res.Matches, func(i, j int) bool {
		di, dj := res.Matches[i], res.Matches[j]
		if di.Date == "date unknown" && dj.Date != "date unknown" {
			return false
		}
		if dj.Date == "date unknown" && di.Date != "date unknown" {
			return true
		}
		if f.Order == "desc" {
			return di.Date > dj.Date
		}
		return di.Date < dj.Date
	})

	limit := f.Limit
	if limit <= 0 {
		limit = 50
	}
	if limit > 1000 {
		limit = 1000
	}
	if len(res.Matches) > limit {
		res.Matches = res.Matches[:limit]
	}
	res.Shown = len(res.Matches)
	res.Description = describeMatchFilter(f, teamKey, homeKey, awayKey, compID, res.Total)
	return res, nil
}

func endOfDay(t time.Time) time.Time {
	return t.Add(24*time.Hour - time.Second)
}

func describeMatchFilter(f MatchFilter, teamKey, homeKey, awayKey, compID string, total int) string {
	var parts []string
	if teamKey != "" {
		parts = append(parts, fmt.Sprintf("team %s (either side)", normalize.DisplayFor(teamKey)))
	}
	if homeKey != "" {
		parts = append(parts, fmt.Sprintf("home: %s", normalize.DisplayFor(homeKey)))
	}
	if awayKey != "" {
		parts = append(parts, fmt.Sprintf("away: %s", normalize.DisplayFor(awayKey)))
	}
	if compID != "" {
		parts = append(parts, "competition "+dataset.CompetitionDisplay[compID])
	}
	if f.Season > 0 {
		parts = append(parts, fmt.Sprintf("season %d", f.Season))
	}
	if strings.TrimSpace(f.DateFrom) != "" || strings.TrimSpace(f.DateTo) != "" {
		parts = append(parts, fmt.Sprintf("dates %s..%s", orAny(strings.TrimSpace(f.DateFrom)), orAny(strings.TrimSpace(f.DateTo))))
	}
	if strings.TrimSpace(f.Round) != "" {
		parts = append(parts, "round "+f.Round)
	}
	if strings.TrimSpace(f.Stage) != "" {
		parts = append(parts, "stage "+f.Stage)
	}
	if f.DerbyOnly {
		parts = append(parts, "derbies only")
	}
	if len(parts) == 0 {
		parts = append(parts, "no filters")
	}
	noun := "matches"
	if total == 1 {
		noun = "match"
	}
	return fmt.Sprintf("Found %d %s — %s", total, noun, strings.Join(parts, "; "))
}

func orAny(s string) string {
	if s == "" {
		return "…"
	}
	return s
}

// HeadToHeadResult is the outcome of a head-to-head comparison.
type HeadToHeadResult struct {
	TeamA       string // canonical display of team A
	TeamB       string
	Matches     []MatchView
	WinsA       int // team A victories
	Draws       int
	WinsB       int
	GoalsA      int
	GoalsB      int
	Competition string // filter description
	Note        string
}

// Text renders the head-to-head answer in the specification's style.
func (r HeadToHeadResult) Text() string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s vs %s — head-to-head%s\n", r.TeamA, r.TeamB, r.Competition)
	fmt.Fprintf(&b, "Matches in dataset: %d\n", len(r.Matches))
	fmt.Fprintf(&b, "Head-to-head in dataset: %s %d wins, %s %d wins, %d draws (goals %d-%d)\n",
		r.TeamA, r.WinsA, r.TeamB, r.WinsB, r.Draws, r.GoalsA, r.GoalsB)
	if len(r.Matches) > 0 {
		last := r.Matches[len(r.Matches)-1]
		fmt.Fprintf(&b, "Most recent: %s\n", formatMatchLine(last))
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", r.Note)
	}
	b.WriteString("\n")
	b.WriteString(formatMatchLines(r.Matches))
	return b.String()
}

// HeadToHead compares two teams across the dataset (optionally narrowed to
// one competition and/or season). Matches are returned chronologically.
func (e *Engine) HeadToHead(teamA, teamB, competition string, season int) (HeadToHeadResult, error) {
	var res HeadToHeadResult
	kA, dA, err := e.ResolveTeam(teamA)
	if err != nil {
		return res, err
	}
	kB, dB, err := e.ResolveTeam(teamB)
	if err != nil {
		return res, err
	}
	res.TeamA, res.TeamB = dA, dB
	if kA == kB {
		res.Note = fmt.Sprintf("team_a and team_b both resolve to the same club (%s); this tool compares two different teams — use search_matches or team_stats with team=%s instead", dA, dA)
		return res, nil
	}
	compID := ""
	if strings.TrimSpace(competition) != "" {
		id, err := e.ResolveCompetition(competition)
		if err != nil {
			return res, err
		}
		compID = id
	}
	if compID != "" {
		res.Competition = " (" + dataset.CompetitionDisplay[compID] + ")"
	}
	if season > 0 {
		res.Competition += fmt.Sprintf(", season %d", season)
	}

	// Iterate the smaller team's match list.
	listA := e.G.MatchesOf(kA)
	listB := e.G.MatchesOf(kB)
	small, other := listA, kA
	if len(listB) < len(listA) {
		small, other = listB, kB
	}
	_ = other
	for _, id := range small {
		m := e.DS.Matches[id]
		involves := (m.HomeKey == kA && m.AwayKey == kB) || (m.HomeKey == kB && m.AwayKey == kA)
		if !involves {
			continue
		}
		if compID != "" && m.Competition != compID {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		res.Matches = append(res.Matches, NewMatchView(m))
		// Tally from team A's perspective.
		aGoals, bGoals := m.AwayGoals, m.HomeGoals
		if m.HomeKey == kA {
			aGoals, bGoals = m.HomeGoals, m.AwayGoals
		}
		res.GoalsA += aGoals
		res.GoalsB += bGoals
		switch {
		case aGoals > bGoals:
			res.WinsA++
		case aGoals == bGoals:
			res.Draws++
		default:
			res.WinsB++
		}
	}
	sort.SliceStable(res.Matches, func(i, j int) bool {
		return res.Matches[i].Date < res.Matches[j].Date
	})
	if len(res.Matches) == 0 {
		res.Note = "no matches between these teams in the dataset with the given filters"
	}
	return res, nil
}
