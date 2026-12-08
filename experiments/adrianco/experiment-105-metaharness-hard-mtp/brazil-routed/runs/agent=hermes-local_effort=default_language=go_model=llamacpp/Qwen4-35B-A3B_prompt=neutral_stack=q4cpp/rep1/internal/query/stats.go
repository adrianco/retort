package query

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/graph"
	"brazilian-soccer-mcp/internal/normalize"
	"fmt"
	"sort"
	"strings"
)

// TeamAggregate accumulates one team's numbers inside a scope.
type TeamAggregate struct {
	Key          string
	Display      string
	Matches      int
	GoalsFor     int
	GoalsAgainst int
	HomeMatches  int
	HomeWins     int
	AwayMatches  int
	AwayWins     int
}

// CompStatsResult is the outcome of a competition statistics query.
type CompStatsResult struct {
	Competition      string
	Display          string
	Season           int // 0 = all seasons
	Matches          int
	TotalGoals       int
	AvgGoalsPerMatch float64
	HomeWins         int
	Draws            int
	AwayWins         int
	HomeWinRate      float64
	AwayWinRate      float64
	TopScorers       []TeamAggregate // top 5 by goals for
	BestHomeRecord   *TeamAggregate  // best home win rate (min 5 home games)
	BestAwayRecord   *TeamAggregate  // best away win rate (min 5 away games)
	BiggestWin       *MatchView
	Sources          []string
	Seasons          []int
	Note             string
}

// Text renders the competition statistics answer in the specification's style.
func (r CompStatsResult) Text() string {
	var b strings.Builder
	scope := "all seasons"
	if r.Season > 0 {
		scope = fmt.Sprintf("season %d", r.Season)
	}
	fmt.Fprintf(&b, "%s — %s\n", r.Display, scope)
	fmt.Fprintf(&b, "- Matches: %d, Goals: %d, Average goals per match: %.2f\n",
		r.Matches, r.TotalGoals, r.AvgGoalsPerMatch)
	fmt.Fprintf(&b, "- Home wins: %d (%.1f%%), Draws: %d, Away wins: %d (%.1f%%)\n",
		r.HomeWins, r.HomeWinRate, r.Draws, r.AwayWins, r.AwayWinRate)
	if len(r.TopScorers) > 0 {
		b.WriteString("- Top scoring teams:\n")
		for i, t := range r.TopScorers {
			fmt.Fprintf(&b, "  %d. %s: %d goals in %d matches\n", i+1, t.Display, t.GoalsFor, t.Matches)
		}
	}
	if r.BestHomeRecord != nil {
		t := r.BestHomeRecord
		fmt.Fprintf(&b, "- Best home record: %s (%d wins in %d home matches, %.1f%%)\n",
			t.Display, t.HomeWins, t.HomeMatches, homeWinRate(t))
	}
	if r.BestAwayRecord != nil {
		t := r.BestAwayRecord
		fmt.Fprintf(&b, "- Best away record: %s (%d wins in %d away matches, %.1f%%)\n",
			t.Display, t.AwayWins, t.AwayMatches, awayWinRate(t))
	}
	if r.BiggestWin != nil {
		fmt.Fprintf(&b, "- Biggest win: %s\n", formatMatchLine(*r.BiggestWin))
	}
	if len(r.Sources) > 0 {
		fmt.Fprintf(&b, "- Sources: %s\n", strings.Join(r.Sources, ", "))
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", r.Note)
	}
	return strings.TrimRight(b.String(), "\n")
}

func homeWinRate(t *TeamAggregate) float64 {
	if t.HomeMatches == 0 {
		return 0
	}
	return 100 * float64(t.HomeWins) / float64(t.HomeMatches)
}

func awayWinRate(t *TeamAggregate) float64 {
	if t.AwayMatches == 0 {
		return 0
	}
	return 100 * float64(t.AwayWins) / float64(t.AwayMatches)
}

// CompetitionStats aggregates goals, results, top scorers and best home/away
// records for one competition, optionally for a single season.
func (e *Engine) CompetitionStats(competition string, season int) (CompStatsResult, error) {
	var res CompStatsResult
	compID, err := e.ResolveCompetition(competition)
	if err != nil {
		return res, err
	}
	if compID == "" {
		return res, fmt.Errorf("competition is required")
	}
	res.Competition = compID
	res.Display = dataset.CompetitionDisplay[compID]
	res.Season = season

	var matches []dataset.Match
	if season > 0 {
		for _, id := range e.DS.ByCompetitionSeason[dataset.SeasonKey(compID, season)] {
			matches = append(matches, e.DS.Matches[id])
		}
	} else {
		for _, m := range e.DS.Matches {
			if m.Competition == compID {
				matches = append(matches, m)
			}
		}
	}
	if len(matches) == 0 {
		if season > 0 {
			return res, fmt.Errorf("no %s matches found for season %d", res.Display, season)
		}
		return res, fmt.Errorf("no matches found for %s", res.Display)
	}

	byTeam := map[string]*TeamAggregate{}
	teamAgg := func(key string) *TeamAggregate {
		t := byTeam[key]
		if t == nil {
			t = &TeamAggregate{Key: key, Display: normalize.DisplayFor(key)}
			byTeam[key] = t
		}
		return t
	}

	var biggest *dataset.Match
	seasonSet := map[int]bool{}
	for _, m := range matches {
		res.Matches++
		res.TotalGoals += m.HomeGoals + m.AwayGoals
		switch m.Result() {
		case "H":
			res.HomeWins++
		case "A":
			res.AwayWins++
		default:
			res.Draws++
		}
		h := teamAgg(m.HomeKey)
		h.Matches++
		h.GoalsFor += m.HomeGoals
		h.GoalsAgainst += m.AwayGoals
		h.HomeMatches++
		if m.HomeGoals > m.AwayGoals {
			h.HomeWins++
		}
		a := teamAgg(m.AwayKey)
		a.Matches++
		a.GoalsFor += m.AwayGoals
		a.GoalsAgainst += m.HomeGoals
		a.AwayMatches++
		if m.AwayGoals > m.HomeGoals {
			a.AwayWins++
		}
		res.Sources = appendUnique(res.Sources, m.Source)
		if m.Season > 0 {
			seasonSet[m.Season] = true
		}
		if biggest == nil || m.GoalDifference() > biggest.GoalDifference() ||
			(m.GoalDifference() == biggest.GoalDifference() && m.HomeGoals+m.AwayGoals > biggest.HomeGoals+biggest.AwayGoals) {
			biggest = &m
		}
	}
	if season > 0 {
		res.Seasons = []int{season}
	} else {
		for s := range seasonSet {
			res.Seasons = append(res.Seasons, s)
		}
		sort.Ints(res.Seasons)
	}
	res.AvgGoalsPerMatch = float64(res.TotalGoals) / float64(res.Matches)
	res.HomeWinRate = 100 * float64(res.HomeWins) / float64(res.Matches)
	res.AwayWinRate = 100 * float64(res.AwayWins) / float64(res.Matches)

	// Top scorers (teams with most goals for).
	var all []*TeamAggregate
	for _, t := range byTeam {
		all = append(all, t)
	}
	sort.Slice(all, func(i, j int) bool {
		if all[i].GoalsFor != all[j].GoalsFor {
			return all[i].GoalsFor > all[j].GoalsFor
		}
		return all[i].Display < all[j].Display
	})
	for i, t := range all {
		if i >= 5 {
			break
		}
		res.TopScorers = append(res.TopScorers, *t)
	}

	// Best home/away records (minimum 5 games to avoid small-sample noise).
	const minGames = 5
	var bestHome, bestAway *TeamAggregate
	for _, t := range all {
		if t.HomeMatches >= minGames && (bestHome == nil || homeWinRate(t) > homeWinRate(bestHome)) {
			bestHome = t
		}
		if t.AwayMatches >= minGames && (bestAway == nil || awayWinRate(t) > awayWinRate(bestAway)) {
			bestAway = t
		}
	}
	res.BestHomeRecord = bestHome
	res.BestAwayRecord = bestAway
	if biggest != nil {
		v := NewMatchView(*biggest)
		res.BiggestWin = &v
	}
	if len(res.Seasons) > 1 {
		res.Note = fmt.Sprintf("statistics cover %d seasons (%s); pass season=N for a single-season view",
			len(res.Seasons), seasonRangeLabel(res.Seasons))
	}
	return res, nil
}

func seasonRangeLabel(seasons []int) string {
	if len(seasons) == 0 {
		return "n/a"
	}
	if len(seasons) == 1 {
		return fmt.Sprintf("%d", seasons[0])
	}
	return fmt.Sprintf("%d-%d", seasons[0], seasons[len(seasons)-1])
}

// BiggestWinsResult is the outcome of a biggest-wins query.
type BiggestWinsResult struct {
	Competition string
	Wins        []MatchView
	Margins     []int // goal difference per win, parallel to Wins
	Note        string
}

// Text renders the biggest-wins answer.
func (r BiggestWinsResult) Text() string {
	var b strings.Builder
	scope := "all competitions"
	if r.Competition != "" {
		scope = r.Competition
	}
	fmt.Fprintf(&b, "Biggest victories in %s:\n", scope)
	for i, w := range r.Wins {
		fmt.Fprintf(&b, "%d. %s (margin %d)\n", i+1, formatMatchLine(w), r.Margins[i])
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "\nNote: %s", r.Note)
	}
	return b.String()
}

// BiggestWins returns the largest winning margins in the dataset (or one
// competition), sorted by margin then total goals.
func (e *Engine) BiggestWins(competition string, limit int) (BiggestWinsResult, error) {
	var res BiggestWinsResult
	compID := ""
	if strings.TrimSpace(competition) != "" {
		id, err := e.ResolveCompetition(competition)
		if err != nil {
			return res, err
		}
		compID = id
		res.Competition = dataset.CompetitionDisplay[compID]
	} else {
		res.Competition = "all competitions"
	}

	type scored struct {
		m      dataset.Match
		margin int
	}
	var all []scored
	for _, m := range e.DS.Matches {
		if compID != "" && m.Competition != compID {
			continue
		}
		all = append(all, scored{m, m.GoalDifference()})
	}
	sort.SliceStable(all, func(i, j int) bool {
		if all[i].margin != all[j].margin {
			return all[i].margin > all[j].margin
		}
		gi := all[i].m.HomeGoals + all[i].m.AwayGoals
		gj := all[j].m.HomeGoals + all[j].m.AwayGoals
		if gi != gj {
			return gi > gj
		}
		return all[i].m.Date.Before(all[j].m.Date)
	})
	if limit <= 0 {
		limit = 10
	}
	if limit > 100 {
		limit = 100
	}
	if len(all) > limit {
		all = all[:limit]
	}
	for _, s := range all {
		res.Wins = append(res.Wins, NewMatchView(s.m))
		res.Margins = append(res.Margins, s.margin)
	}
	if len(res.Wins) == 0 {
		res.Note = "no matches found with the given filters"
	}
	return res, nil
}

// DerbyResult is the outcome of a derby-only search (wraps SearchMatches).
type DerbyResult = MatchSearchResult

// GraphSummaryText renders the knowledge-graph summary plus dataset
// coverage, used by the graph_summary tool and the `info` CLI command.
func (e *Engine) GraphSummaryText() string {
	s := e.G.Summary()
	var b strings.Builder
	b.WriteString("Knowledge graph summary\n")
	b.WriteString("-----------------------\n")
	b.WriteString("Nodes:\n")
	nodeOrder := []string{graph.NodeTeam, graph.NodePlayer, graph.NodeMatch, graph.NodeCompetition, graph.NodeSeason}
	for _, n := range nodeOrder {
		fmt.Fprintf(&b, "  %-12s %d\n", n, s.Nodes[n])
	}
	b.WriteString("Edges:\n")
	edgeOrder := []string{graph.EdgeHomeTeam, graph.EdgeAwayTeam, graph.EdgeInCompetition, graph.EdgeInSeason, graph.EdgePlaysFor, graph.EdgePlayedAgainst}
	for _, ed := range edgeOrder {
		fmt.Fprintf(&b, "  %-16s %d\n", ed, s.Edges[ed])
	}

	b.WriteString("\nDataset coverage\n")
	b.WriteString("-----------------\n")
	for _, r := range e.DS.Reports {
		fmt.Fprintf(&b, "  %-38s %6d rows read, %6d kept", r.Path, r.RowsRead, r.RowsKept)
		if r.RowsSkipped > 0 {
			fmt.Fprintf(&b, ", %d skipped", r.RowsSkipped)
		}
		b.WriteString("\n")
		for _, w := range r.Warnings {
			fmt.Fprintf(&b, "      warning: %s\n", w)
		}
	}
	fmt.Fprintf(&b, "\n  Deduplicated fixtures: %d duplicate records merged (same date+teams recorded in two files)\n", e.DS.DedupRemoved())
	fmt.Fprintf(&b, "  Skipped artifact rows: %d (home club == away club after normalization)\n", e.DS.SelfMatchesSkipped())
	fmt.Fprintf(&b, "  Players: %d (Brazilian: %d)\n", len(e.DS.Players), e.brazilianPlayerCount())
	if len(e.DS.Warnings) > 0 {
		fmt.Fprintf(&b, "  Dataset warnings (%d):\n", len(e.DS.Warnings))
		for _, w := range e.DS.Warnings {
			fmt.Fprintf(&b, "    - %s\n", w)
		}
	}
	return b.String()
}

func (e *Engine) brazilianPlayerCount() int {
	n := 0
	for i := range e.DS.Players {
		if strings.EqualFold(e.DS.Players[i].Nationality, "Brazil") {
			n++
		}
	}
	return n
}

// DatasetInfoText renders a concise dataset overview (used by the `info`
// CLI command and the datasets MCP resource).
func (e *Engine) DatasetInfoText() string {
	var b strings.Builder
	b.WriteString("Brazilian Soccer knowledge graph — dataset overview\n")
	b.WriteString("===================================================\n\n")
	comp := e.ListCompetitions()
	b.WriteString(comp.Text())
	b.WriteString("\n\n")
	fmt.Fprintf(&b, "Players: %d in the FIFA database (%d Brazilian).\n", len(e.DS.Players), e.brazilianPlayerCount())
	fmt.Fprintf(&b, "Teams: %d canonical teams across all match files.\n", len(e.DS.Teams))
	b.WriteString("\nData notes:\n")
	b.WriteString("- Team names are canonicalized across files (accents, state suffixes, club aliases).\n")
	b.WriteString("- Duplicate fixtures recorded in two files are merged (primary source kept).\n")
	b.WriteString("- The extended dataset's own 'Série A/B/C' labels are separate competitions from the\n")
	b.WriteString("  dedicated Brasileirão files; Copa do Brasil rows from both are merged.\n")
	b.WriteString("- The FIFA player snapshot covers only some Brazilian clubs (no Flamengo, Palmeiras,\n")
	b.WriteString("  São Paulo or Corinthians); queries for those clubs report this honestly.\n")
	return b.String()
}
