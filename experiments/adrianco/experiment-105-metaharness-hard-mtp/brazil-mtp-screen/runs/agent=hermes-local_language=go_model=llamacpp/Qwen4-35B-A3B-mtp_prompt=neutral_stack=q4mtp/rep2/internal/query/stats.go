package query

import (
	"fmt"
	"sort"
	"strconv"
	"strings"

	"brazilian-soccer-mcp/internal/store"
	"brazilian-soccer-mcp/internal/textutil"
)

// ---------------------------------------------------------------------------
// Team statistics
// ---------------------------------------------------------------------------

// TeamStatsParams are the inputs of the team_stats tool.
type TeamStatsParams struct {
	Team        string
	Competition string
	Season      int
	Venue       string // "", "home", "away"
	Source      string // optional source-file name substring
}

// HomeAwayRecord is a win/draw/loss tally for home or away matches.
type HomeAwayRecord struct {
	Matches      int     `json:"matches"`
	Wins         int     `json:"wins"`
	Draws        int     `json:"draws"`
	Losses       int     `json:"losses"`
	GoalsFor     int     `json:"goals_for"`
	GoalsAgainst int     `json:"goals_against"`
	WinRate      float64 `json:"win_rate"`
}

// CompRecord is a team's record within one competition.
type CompRecord struct {
	Competition  string `json:"competition"`
	Display      string `json:"display"`
	Matches      int    `json:"matches"`
	Wins         int    `json:"wins"`
	Draws        int    `json:"draws"`
	Losses       int    `json:"losses"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
}

// SeasonRecord is a team's record within one season.
type SeasonRecord struct {
	Season       int `json:"season"`
	Matches      int `json:"matches"`
	Wins         int `json:"wins"`
	Draws        int `json:"draws"`
	Losses       int `json:"losses"`
	GoalsFor     int `json:"goals_for"`
	GoalsAgainst int `json:"goals_against"`
}

// TeamStatsResult is the output of the team_stats tool.
type TeamStatsResult struct {
	Query         string         `json:"query"`
	Team          string         `json:"team"`
	Scope         string         `json:"scope"`
	Matches       int            `json:"matches"`
	Wins          int            `json:"wins"`
	Draws         int            `json:"draws"`
	Losses        int            `json:"losses"`
	GoalsFor      int            `json:"goals_for"`
	GoalsAgainst  int            `json:"goals_against"`
	Points        int            `json:"points"`
	WinRate       float64        `json:"win_rate"`
	GoalsPerMatch float64        `json:"goals_per_match"`
	Home          HomeAwayRecord `json:"home"`
	Away          HomeAwayRecord `json:"away"`
	ByCompetition []CompRecord   `json:"by_competition,omitempty"`
	BySeason      []SeasonRecord `json:"by_season,omitempty"`
	Form          []string       `json:"form,omitempty"` // last 5 results, most recent first
	Impaired      int            `json:"impaired_matches"`
	Note          string         `json:"note,omitempty"`
	Suggestions   []string       `json:"suggestions,omitempty"`
}

// TeamStats computes a team's record, optionally narrowed by competition,
// season and venue.
func (e *Engine) TeamStats(p TeamStatsParams) (TeamStatsResult, error) {
	res := TeamStatsResult{Query: p.Team}
	if strings.TrimSpace(p.Team) == "" {
		return res, fmt.Errorf("team_stats requires a team name")
	}
	tr := e.ResolveTeam(p.Team)
	if !tr.Found {
		res.Note = fmt.Sprintf("No matches found for team %q.", p.Team)
		res.Suggestions = tr.Suggestions
		return res, nil
	}
	res.Team = e.teamDisplayName(tr.Keys.Base)

	f := MatchFilter{}
	if p.Competition != "" {
		comp, ok := e.ResolveCompetition(p.Competition)
		if !ok {
			return res, fmt.Errorf("unknown competition %q (available: %s)", p.Competition, e.competitionList())
		}
		f.Competition = comp
	}
	f.Season = p.Season
	f.Source = p.Source
	ids := e.applyFilter(tr.MatchIDs, f)

	// When a specific competition and season are requested, the datasets
	// often cover that scope in more than one independent file. Summing them
	// would double-count the same season, so narrow to the primary source
	// (same convention as league_standings) unless the user pinned a source.
	if p.Source == "" && f.Competition != "" && p.Season > 0 {
		if primary, alts := e.pickSource(f.Competition, p.Season); len(alts) > 0 {
			f.Source = primary
			scoped := e.applyFilter(tr.MatchIDs, f)
			if len(scoped) > 0 {
				ids = scoped
				parts := make([]string, 0, len(alts))
				for _, a := range alts {
					parts = append(parts, fmt.Sprintf("%s (%d matches)", a.Source, a.Matches))
				}
				res.Note = fmt.Sprintf(
					"Computed from %s. The datasets are independent: other files also contain this competition and season [%s] with different records; pass source=... to query them.",
					primary, strings.Join(parts, ", "))
			} else {
				f.Source = ""
				res.Note = fmt.Sprintf(
					"No matches for this team in %s for this competition and season; results below aggregate all sources instead.", primary)
			}
		}
	}

	var scope []string
	scope = append(scope, "all competitions")
	if p.Competition != "" {
		scope = append(scope, displayCompetition(f.Competition))
	}
	if p.Season > 0 {
		scope = append(scope, fmt.Sprintf("season %d", p.Season))
	}
	venue := strings.ToLower(strings.TrimSpace(p.Venue))
	switch venue {
	case "", "all":
	case "home", "at home":
		scope = append(scope, "home matches only")
	case "away", "on the road":
		scope = append(scope, "away matches only")
	default:
		return res, fmt.Errorf("venue must be one of: all, home, away (got %q)", p.Venue)
	}
	res.Scope = strings.Join(scope, ", ")

	// group counters
	type tally struct{ w, d, l, gf, ga, n int }
	overall := tally{}
	home := tally{}
	away := tally{}
	byComp := map[string]*tally{}
	bySeason := map[int]*tally{}
	var validIDs, allIDs []int

	for _, id := range ids {
		m := &e.s.Matches[id]
		side := 0
		if textutil.KeysIntersect(m.HomeKeys, tr.Keys.Keys) {
			side = 1
		} else if textutil.KeysIntersect(m.AwayKeys, tr.Keys.Keys) {
			side = 2
		}
		if side == 0 {
			continue
		}
		if venue == "home" && side != 1 {
			continue
		}
		if venue == "away" && side != 2 {
			continue
		}
		allIDs = append(allIDs, id)

		gf, ga := m.AwayGoals, m.HomeGoals
		if side == 1 {
			gf, ga = m.HomeGoals, m.AwayGoals
		}
		add := func(t *tally) {
			t.n++
			t.gf += gf
			t.ga += ga
			if gf > ga {
				t.w++
			} else if gf == ga {
				t.d++
			} else {
				t.l++
			}
		}
		if !m.GoalsValid {
			overall.n++ // count the fixture, but not the result
			continue
		}
		validIDs = append(validIDs, id)
		add(&overall)
		if side == 1 {
			add(&home)
		} else {
			add(&away)
		}
		if byComp[m.Competition] == nil {
			byComp[m.Competition] = &tally{}
		}
		add(byComp[m.Competition])
		if m.Season > 0 {
			if bySeason[m.Season] == nil {
				bySeason[m.Season] = &tally{}
			}
			add(bySeason[m.Season])
		}
	}

	res.Matches = overall.n
	res.Impaired = overall.n - len(validIDs)
	res.Wins, res.Draws, res.Losses = overall.w, overall.d, overall.l
	res.GoalsFor, res.GoalsAgainst = overall.gf, overall.ga
	res.Points = overall.w*3 + overall.d
	if overall.n > 0 {
		res.WinRate = round1(float64(overall.w) / float64(overall.n) * 100)
	}
	if len(validIDs) > 0 {
		res.GoalsPerMatch = round2(float64(overall.gf+overall.ga) / float64(len(validIDs)))
	}
	res.Home = toHomeAway(home)
	res.Away = toHomeAway(away)

	comps := make([]string, 0, len(byComp))
	for c := range byComp {
		comps = append(comps, c)
	}
	sort.Strings(comps)
	for _, c := range comps {
		t := byComp[c]
		res.ByCompetition = append(res.ByCompetition, CompRecord{
			Competition: c, Display: displayCompetition(c),
			Matches: t.n, Wins: t.w, Draws: t.d, Losses: t.l,
			GoalsFor: t.gf, GoalsAgainst: t.ga,
		})
	}
	seasons := make([]int, 0, len(bySeason))
	for y := range bySeason {
		seasons = append(seasons, y)
	}
	sort.Ints(seasons)
	for _, y := range seasons {
		t := bySeason[y]
		res.BySeason = append(res.BySeason, SeasonRecord{
			Season: y, Matches: t.n, Wins: t.w, Draws: t.d, Losses: t.l,
			GoalsFor: t.gf, GoalsAgainst: t.ga,
		})
	}

	// recent form from valid matches, most recent first
	e.sortMatchesDesc(validIDs)
	for _, id := range validIDs {
		if len(res.Form) == 5 {
			break
		}
		m := &e.s.Matches[id]
		side := 1
		if !textutil.KeysIntersect(m.HomeKeys, tr.Keys.Keys) {
			side = 2
		}
		gf, ga := m.AwayGoals, m.HomeGoals
		if side == 1 {
			gf, ga = m.HomeGoals, m.AwayGoals
		}
		switch {
		case gf > ga:
			res.Form = append(res.Form, "W")
		case gf == ga:
			res.Form = append(res.Form, "D")
		default:
			res.Form = append(res.Form, "L")
		}
	}

	// Transparency note when several independent files contributed.
	if res.Note == "" && len(allIDs) > 0 {
		srcCount := map[string]int{}
		for _, id := range allIDs {
			srcCount[e.s.Matches[id].Source]++
		}
		if len(srcCount) > 1 {
			parts := make([]string, 0, len(srcCount))
			for src := range srcCount {
				parts = append(parts, src)
			}
			sort.Strings(parts)
			res.Note = fmt.Sprintf("Aggregated across %d independent source files (%s); pass source=... to restrict to one.",
				len(srcCount), strings.Join(parts, ", "))
		}
	}
	return res, nil
}

func toHomeAway(t struct{ w, d, l, gf, ga, n int }) HomeAwayRecord {
	r := HomeAwayRecord{Matches: t.n, Wins: t.w, Draws: t.d, Losses: t.l, GoalsFor: t.gf, GoalsAgainst: t.ga}
	if t.n > 0 {
		r.WinRate = round1(float64(t.w) / float64(t.n) * 100)
	}
	return r
}

func round1(f float64) float64 { return float64(int(f*10+0.5)) / 10 }
func round2(f float64) float64 { return float64(int(f*100+0.5)) / 100 }

// ---------------------------------------------------------------------------
// League standings
// ---------------------------------------------------------------------------

// StandingRow is one row of a computed league table.
type StandingRow struct {
	Rank         int    `json:"rank"`
	Team         string `json:"team"`
	Base         string `json:"base"`
	Played       int    `json:"played"`
	Wins         int    `json:"wins"`
	Draws        int    `json:"draws"`
	Losses       int    `json:"losses"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
	GoalDiff     int    `json:"goal_diff"`
	Points       int    `json:"points"`
	Champion     bool   `json:"champion,omitempty"`
}

// SourceAlt records an alternative data source for the same competition.
type SourceAlt struct {
	Source  string `json:"source"`
	Matches int    `json:"matches"`
}

// StandingsResult is the output of the league_standings tool.
type StandingsResult struct {
	Competition     string        `json:"competition"`
	Display         string        `json:"display"`
	Season          int           `json:"season"`
	Source          string        `json:"source"`
	Note            string        `json:"note,omitempty"`
	Rows            []StandingRow `json:"rows"`
	Alternatives    []SourceAlt   `json:"alternatives,omitempty"`
	ImpairedMatches int           `json:"impaired_matches"`
}

// teamGrouper disambiguates team grouping keys within a scope of matches.
// Promotion in NormalizeTeam already separates clubs whose state qualifier
// is part of their identity ("Atletico-MG" → "atletico mineiro"); the grouper
// handles the remaining cases where one base key appears with several state
// qualifiers inside a single source (Copa do Brasil has Flamengo-RJ and
// Flamengo-PI, Botafogo-RJ/-SP/-PB, Santos-SP/-AP, ...): state-qualified
// records are then grouped separately within that scope.
type teamGrouper struct {
	states map[string]map[string]bool // base → distinct states in scope
}

func newTeamGrouper(ids []int, s *store.Store) *teamGrouper {
	g := &teamGrouper{states: map[string]map[string]bool{}}
	for _, id := range ids {
		m := &s.Matches[id]
		if m.HomeState != "" {
			g.add(m.HomeBase, m.HomeState)
		}
		if m.AwayState != "" {
			g.add(m.AwayBase, m.AwayState)
		}
	}
	return g
}

func (g *teamGrouper) add(base, state string) {
	if g.states[base] == nil {
		g.states[base] = map[string]bool{}
	}
	g.states[base][state] = true
}

// key returns the grouping key for one side of a match within the scope.
func (g *teamGrouper) key(base, state string) string {
	if len(g.states[base]) <= 1 || state == "" {
		return base
	}
	return base + " " + state
}

// displayFor picks the most frequent raw spelling for a group of records.
func displayFor(raws map[string]int) string {
	best, bestN := "", -1
	for raw, n := range raws {
		if n > bestN || (n == bestN && len(raw) > len(best)) {
			best, bestN = raw, n
		}
	}
	return best
}

// venueTally is a win/draw/loss + goals tally for one team at one venue.
type venueTally struct{ n, w, d, l, gf, ga int }

// venueRanking returns the top teams by win rate at one venue within a scope,
// requiring at least minMatches venue matches to avoid tiny-sample noise.
func venueRanking(tabs map[string]*venueTally, raws map[string]map[string]int, minMatches int) []VenueRecord {
	keys := make([]string, 0, len(tabs))
	for k, t := range tabs {
		if t.n >= minMatches {
			keys = append(keys, k)
		}
	}
	sort.Slice(keys, func(i, j int) bool {
		a, b := tabs[keys[i]], tabs[keys[j]]
		aw, bw := float64(a.w)/float64(a.n), float64(b.w)/float64(b.n)
		if aw != bw {
			return aw > bw
		}
		ap, bp := a.w*3+a.d, b.w*3+b.d
		if ap != bp {
			return ap > bp
		}
		return keys[i] < keys[j]
	})
	if len(keys) > 5 {
		keys = keys[:5]
	}
	var out []VenueRecord
	for _, k := range keys {
		t := tabs[k]
		display := displayFor(raws[k])
		if display == "" {
			display = k
		}
		out = append(out, VenueRecord{
			Team: display, TeamKey: k, Matches: t.n, Wins: t.w, Draws: t.d, Losses: t.l,
			GoalsFor: t.gf, GoalsAgainst: t.ga, WinRate: round1(float64(t.w) / float64(t.n) * 100),
		})
	}
	return out
}

// pickSource chooses the primary source file for a competition+season and
// lists the alternatives that also cover it.
func (e *Engine) pickSource(comp string, season int) (string, []SourceAlt) {
	sources := e.s.SourcesForComp(comp)
	var preferred []string
	switch comp {
	case store.CompBrasileirao:
		preferred = []string{"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv"}
	case store.CompCopaDoBrasil:
		preferred = []string{"Brazilian_Cup_Matches.csv", "BR-Football-Dataset.csv"}
	case store.CompLibertadores:
		preferred = []string{"Libertadores_Matches.csv", "BR-Football-Dataset.csv"}
	default:
		preferred = []string{"BR-Football-Dataset.csv"}
	}
	countFor := func(src string) int {
		return len(e.s.MatchesFor(comp, season, src))
	}
	for _, p := range preferred {
		if sources[p] > 0 && countFor(p) > 0 {
			var alts []SourceAlt
			for src := range sources {
				if src == p {
					continue
				}
				if n := countFor(src); n > 0 {
					alts = append(alts, SourceAlt{Source: src, Matches: n})
				}
			}
			sort.Slice(alts, func(i, j int) bool { return alts[i].Source < alts[j].Source })
			return p, alts
		}
	}
	// Fallback: whichever source has the most matches for this season.
	best, bestN := "", 0
	var alts []SourceAlt
	for src := range sources {
		n := countFor(src)
		if n > bestN {
			best, bestN = src, n
		}
		if n > 0 && src != best {
			alts = append(alts, SourceAlt{Source: src, Matches: n})
		}
	}
	return best, alts
}

// Standings computes a league table for a competition+season from one
// primary source file.
func (e *Engine) Standings(comp, seasonRaw string) (StandingsResult, error) {
	res := StandingsResult{}
	compID, ok := e.ResolveCompetition(comp)
	if !ok {
		return res, fmt.Errorf("unknown competition %q (available: %s)", comp, e.competitionList())
	}
	res.Competition, res.Display = compID, displayCompetition(compID)
	season, err := strconv.Atoi(strings.TrimSpace(seasonRaw))
	if err != nil || season < 1900 {
		return res, fmt.Errorf("a valid season year is required (got %q)", seasonRaw)
	}
	res.Season = season
	if IsCup(compID) {
		return res, fmt.Errorf("%s is a knockout cup, not a league; use cup_summary to see its rounds and stages", res.Display)
	}
	seasons := e.s.SeasonsForComp(compID)
	if len(seasons) == 0 {
		return res, fmt.Errorf("no matches found for %s", res.Display)
	}
	// Check the season exists for this competition (any source).
	found := false
	for _, y := range seasons {
		if y == season {
			found = true
			break
		}
	}
	if !found {
		return res, fmt.Errorf("no %s matches for season %d; available seasons: %s",
			res.Display, season, seasonList(seasons))
	}

	source, alts := e.pickSource(compID, season)
	res.Source = source
	res.Alternatives = alts

	ids := e.s.MatchesFor(compID, season, source)
	grouper := newTeamGrouper(ids, e.s)
	type row struct{ p, w, d, l, gf, ga, pts int }
	table := map[string]*row{}
	raws := map[string]map[string]int{} // group key → raw spellings seen
	impaired := 0
	for _, id := range ids {
		m := &e.s.Matches[id]
		if !m.GoalsValid {
			impaired++
			continue
		}
		for _, side := range []struct {
			base, state, name string
			gf, ga            int
		}{
			{m.HomeBase, m.HomeState, m.HomeTeam, m.HomeGoals, m.AwayGoals},
			{m.AwayBase, m.AwayState, m.AwayTeam, m.AwayGoals, m.HomeGoals},
		} {
			key := grouper.key(side.base, side.state)
			r := table[key]
			if r == nil {
				r = &row{}
				table[key] = r
			}
			if raws[key] == nil {
				raws[key] = map[string]int{}
			}
			raws[key][side.name]++
			r.p++
			r.gf += side.gf
			r.ga += side.ga
			if side.gf > side.ga {
				r.w++
				r.pts += 3
			} else if side.gf == side.ga {
				r.d++
				r.pts++
			} else {
				r.l++
			}
		}
	}
	res.ImpairedMatches = impaired

	bases := make([]string, 0, len(table))
	for b := range table {
		bases = append(bases, b)
	}
	sort.Slice(bases, func(i, j int) bool {
		ri, rj := table[bases[i]], table[bases[j]]
		// points, then wins, then goal difference, then goals for, then name
		if ri.pts != rj.pts {
			return ri.pts > rj.pts
		}
		if ri.w != rj.w {
			return ri.w > rj.w
		}
		di, dj := ri.gf-ri.ga, rj.gf-rj.ga
		if di != dj {
			return di > dj
		}
		if ri.gf != rj.gf {
			return ri.gf > rj.gf
		}
		return bases[i] < bases[j]
	})
	for i, b := range bases {
		r := table[b]
		display := displayFor(raws[b])
		if display == "" {
			display = b
		}
		sr := StandingRow{
			Rank: i + 1, Team: display, Base: b,
			Played: r.p, Wins: r.w, Draws: r.d, Losses: r.l,
			GoalsFor: r.gf, GoalsAgainst: r.ga, GoalDiff: r.gf - r.ga,
			Points: r.pts,
		}
		if i == 0 {
			sr.Champion = true
		}
		res.Rows = append(res.Rows, sr)
	}

	note := fmt.Sprintf("Standings calculated from %s (%d matches).", source, len(e.s.MatchesFor(compID, season, source))-impaired)
	if len(alts) > 0 {
		parts := make([]string, 0, len(alts))
		for _, a := range alts {
			parts = append(parts, fmt.Sprintf("%s (%d matches)", a.Source, a.Matches))
		}
		note += " The provided datasets are independent: other files also contain " +
			fmt.Sprintf("season %d of this competition [%s] with different records; pass source=... to query them.", season, strings.Join(parts, ", "))
	}
	if impaired > 0 {
		note += fmt.Sprintf(" %d match(es) with missing scores were excluded.", impaired)
	}
	res.Note = note
	return res, nil
}

func seasonList(seasons []int) string {
	if len(seasons) == 0 {
		return "none"
	}
	parts := make([]string, 0, len(seasons))
	for _, y := range seasons {
		parts = append(parts, strconv.Itoa(y))
	}
	return strings.Join(parts, ", ")
}

// ---------------------------------------------------------------------------
// Cup summary (rounds / stages)
// ---------------------------------------------------------------------------

// CupPhase is one round or stage of a knockout competition.
type CupPhase struct {
	Phase    string      `json:"phase"`
	Matches  int         `json:"matches"`
	DateFrom string      `json:"date_from,omitempty"`
	DateTo   string      `json:"date_to,omitempty"`
	Final    bool        `json:"final,omitempty"`
	Fixtures []MatchView `json:"fixtures,omitempty"`
}

// CupSummaryResult is the output of the cup_summary tool.
type CupSummaryResult struct {
	Competition string     `json:"competition"`
	Display     string     `json:"display"`
	Season      int        `json:"season"`
	Source      string     `json:"source"`
	Champion    string     `json:"champion,omitempty"`
	Phases      []CupPhase `json:"phases"`
	Note        string     `json:"note,omitempty"`
}

// CupSummary describes the round/stage structure of a cup competition for a
// season, including the final fixtures and (when determinable) the champion.
func (e *Engine) CupSummary(compRaw string, season int) (CupSummaryResult, error) {
	res := CupSummaryResult{}
	compID, ok := e.ResolveCompetition(compRaw)
	if !ok {
		return res, fmt.Errorf("unknown competition %q (available: %s)", compRaw, e.competitionList())
	}
	res.Competition, res.Display = compID, displayCompetition(compID)
	if !IsCup(compID) {
		return res, fmt.Errorf("%s is a league; use league_standings for its table", res.Display)
	}
	if season <= 0 {
		seasons := e.s.SeasonsForComp(compID)
		if len(seasons) == 0 {
			return res, fmt.Errorf("no matches found for %s", res.Display)
		}
		season = seasons[len(seasons)-1]
		res.Note = fmt.Sprintf("No season given; showing the most recent season with data (%d).", season)
	}
	res.Season = season

	source, _ := e.pickSource(compID, season)
	res.Source = source
	ids := e.s.MatchesFor(compID, season, source)
	if len(ids) == 0 {
		return res, fmt.Errorf("no %s matches for season %d in %s", res.Display, season, source)
	}

	// group by phase
	type phase struct {
		key   string
		order int
		ids   []int
	}
	phases := map[string]*phase{}
	var order []string
	maxRound := 0
	for _, id := range ids {
		m := &e.s.Matches[id]
		key := m.Stage
		ord := 0
		if key == "" {
			if n := roundNumber(m.Round); n >= 0 {
				key = "Round " + m.Round
				ord = n
				if n > maxRound {
					maxRound = n
				}
			} else {
				key = "Other"
			}
		} else {
			// stage ordering: group < round of 16 < quarterfinals < semifinals < final
			ord = stageOrder(key)
		}
		p := phases[key]
		if p == nil {
			p = &phase{key: key, order: ord}
			phases[key] = p
			order = append(order, key)
		}
		if ord > p.order {
			p.order = ord
		}
		p.ids = append(p.ids, id)
	}
	sort.SliceStable(order, func(i, j int) bool {
		pi, pj := phases[order[i]], phases[order[j]]
		if pi.order != pj.order {
			return pi.order < pj.order
		}
		return order[i] < order[j]
	})

	for _, key := range order {
		p := phases[key]
		e.sortMatchesDesc(p.ids)
		cp := CupPhase{Phase: key, Matches: len(p.ids)}
		isFinal := strings.EqualFold(key, "final")
		if !isFinal && maxRound > 0 {
			if n := roundNumber(strings.TrimPrefix(key, "Round ")); n == maxRound {
				isFinal = true
			}
		}
		cp.Final = isFinal
		var first, last = p.ids[len(p.ids)-1], p.ids[0] // desc sort: oldest last
		if !e.s.Matches[first].Date.IsZero() {
			cp.DateFrom = e.s.Matches[first].Date.Format("2006-01-02")
		}
		if !e.s.Matches[last].Date.IsZero() {
			cp.DateTo = e.s.Matches[last].Date.Format("2006-01-02")
		}
		if isFinal || len(p.ids) <= 4 {
			for _, id := range p.ids {
				cp.Fixtures = append(cp.Fixtures, e.MatchViewFor(id))
			}
		}
		res.Phases = append(res.Phases, cp)
	}

	// champion from the final phase
	for _, key := range order {
		p := phases[key]
		isFinal := strings.EqualFold(key, "final") ||
			(maxRound > 0 && roundNumber(strings.TrimPrefix(key, "Round ")) == maxRound)
		if !isFinal {
			continue
		}
		valid := make([]int, 0, len(p.ids))
		for _, id := range p.ids {
			if e.s.Matches[id].GoalsValid {
				valid = append(valid, id)
			}
		}
		switch len(valid) {
		case 1:
			m := &e.s.Matches[valid[0]]
			switch m.Winner() {
			case "home":
				res.Champion = e.teamDisplayName(m.HomeBase)
			case "away":
				res.Champion = e.teamDisplayName(m.AwayBase)
			default:
				res.Champion = "final drawn in regular time"
			}
		case 2:
			// two legs: aggregate goals per team across both fixtures
			goals := map[string]int{}
			bases := map[string]bool{}
			for _, id := range valid {
				m := &e.s.Matches[id]
				bases[m.HomeBase] = true
				bases[m.AwayBase] = true
				goals[m.HomeBase] += m.HomeGoals
				goals[m.AwayBase] += m.AwayGoals
			}
			if len(bases) != 2 {
				res.Champion = "undeterminable from the final-phase results"
				break
			}
			var a, b string
			for base := range bases {
				if a == "" {
					a = base
					continue
				}
				b = base
			}
			ga, gb := goals[a], goals[b]
			switch {
			case ga > gb:
				res.Champion = fmt.Sprintf("%s (aggregate %d-%d)", e.teamDisplayName(a), ga, gb)
			case gb > ga:
				res.Champion = fmt.Sprintf("%s (aggregate %d-%d)", e.teamDisplayName(b), gb, ga)
			default:
				res.Champion = fmt.Sprintf("tied on aggregate (%d-%d); away-goals rule not applied", ga, gb)
			}
		}
		break
	}
	return res, nil
}

func stageOrder(stage string) int {
	switch strings.ToLower(strings.TrimSpace(stage)) {
	case "group stage":
		return 0
	case "round of 16":
		return 1
	case "quarterfinals":
		return 2
	case "semifinals":
		return 3
	case "final":
		return 4
	default:
		return 5
	}
}

// ---------------------------------------------------------------------------
// Competition statistics
// ---------------------------------------------------------------------------

// CompetitionStatsParams are the inputs of the competition_stats tool.
type CompetitionStatsParams struct {
	Competition string
	Season      int
	Source      string
}

// TeamGoalRecord ranks a team by goals scored.
type TeamGoalRecord struct {
	Team          string  `json:"team"`
	Base          string  `json:"base"`
	Matches       int     `json:"matches"`
	GoalsFor      int     `json:"goals_for"`
	GoalsAgainst  int     `json:"goals_against"`
	GoalsPerMatch float64 `json:"goals_per_match"`
}

// CompetitionStatsResult is the output of the competition_stats tool.
type CompetitionStatsResult struct {
	Scope            string           `json:"scope"`
	Competition      string           `json:"competition,omitempty"`
	Season           int              `json:"season,omitempty"`
	Matches          int              `json:"matches"`
	ImpairedMatches  int              `json:"impaired_matches"`
	AvgGoalsPerMatch float64          `json:"avg_goals_per_match"`
	HomeWins         int              `json:"home_wins"`
	Draws            int              `json:"draws"`
	AwayWins         int              `json:"away_wins"`
	HomeWinRate      float64          `json:"home_win_rate"`
	DrawRate         float64          `json:"draw_rate"`
	AwayWinRate      float64          `json:"away_win_rate"`
	AvgHomeGoals     float64          `json:"avg_home_goals"`
	AvgAwayGoals     float64          `json:"avg_away_goals"`
	BiggestWins      []MatchView      `json:"biggest_wins"`
	HighestScoring   []MatchView      `json:"highest_scoring"`
	TopTeams         []TeamGoalRecord `json:"top_scoring_teams"`
	BestHome         []VenueRecord    `json:"best_home_records,omitempty"`
	BestAway         []VenueRecord    `json:"best_away_records,omitempty"`
	Note             string           `json:"note,omitempty"`
}

// VenueRecord is one team's record at a single venue within a scope.
type VenueRecord struct {
	Team         string  `json:"team"`
	TeamKey      string  `json:"team_key"`
	Matches      int     `json:"matches"`
	Wins         int     `json:"wins"`
	Draws        int     `json:"draws"`
	Losses       int     `json:"losses"`
	GoalsFor     int     `json:"goals_for"`
	GoalsAgainst int     `json:"goals_against"`
	WinRate      float64 `json:"win_rate"`
}

// CompetitionStats aggregates goals, results and extremes for a
// competition and/or season.
func (e *Engine) CompetitionStats(p CompetitionStatsParams) (CompetitionStatsResult, error) {
	res := CompetitionStatsResult{}
	f := MatchFilter{Source: p.Source, Season: p.Season}
	scope := "all matches in the dataset"
	if p.Competition != "" {
		comp, ok := e.ResolveCompetition(p.Competition)
		if !ok {
			return res, fmt.Errorf("unknown competition %q (available: %s)", p.Competition, e.competitionList())
		}
		f.Competition = comp
		res.Competition = comp
		scope = displayCompetition(comp)
	}
	if p.Season > 0 {
		scope += fmt.Sprintf(", season %d", p.Season)
	}
	if p.Source != "" {
		scope += ", source " + p.Source
	}
	res.Scope = scope

	ids := e.applyFilter(e.s.MatchesFor(f.Competition, 0, f.Source), f)

	grouper := newTeamGrouper(ids, e.s)
	type teamTally struct{ n, gf, ga int }
	teams := map[string]*teamTally{}
	teamRaws := map[string]map[string]int{} // group key → raw spellings seen
	homeTabs := map[string]*venueTally{}
	awayTabs := map[string]*venueTally{}
	var (
		totalGoals, homeWins, draws, awayWins, valid int
		homeGoals, awayGoals                         int
	)
	for _, id := range ids {
		m := &e.s.Matches[id]
		if !m.GoalsValid {
			res.ImpairedMatches++
			continue
		}
		valid++
		totalGoals += m.HomeGoals + m.AwayGoals
		homeGoals += m.HomeGoals
		awayGoals += m.AwayGoals
		switch m.Winner() {
		case "home":
			homeWins++
		case "away":
			awayWins++
		default:
			draws++
		}
		for i, side := range []struct {
			base, state, name string
			gf, ga            int
		}{
			{m.HomeBase, m.HomeState, m.HomeTeam, m.HomeGoals, m.AwayGoals},
			{m.AwayBase, m.AwayState, m.AwayTeam, m.AwayGoals, m.HomeGoals},
		} {
			key := grouper.key(side.base, side.state)
			t := teams[key]
			if t == nil {
				t = &teamTally{}
				teams[key] = t
			}
			if teamRaws[key] == nil {
				teamRaws[key] = map[string]int{}
			}
			teamRaws[key][side.name]++
			t.n++
			t.gf += side.gf
			t.ga += side.ga

			tabs := homeTabs
			if i == 1 {
				tabs = awayTabs
			}
			v := tabs[key]
			if v == nil {
				v = &venueTally{}
				tabs[key] = v
			}
			v.n++
			v.gf += side.gf
			v.ga += side.ga
			if side.gf > side.ga {
				v.w++
			} else if side.gf == side.ga {
				v.d++
			} else {
				v.l++
			}
		}
	}
	res.Matches = valid + res.ImpairedMatches
	if valid > 0 {
		res.AvgGoalsPerMatch = round2(float64(totalGoals) / float64(valid))
		res.AvgHomeGoals = round2(float64(homeGoals) / float64(valid))
		res.AvgAwayGoals = round2(float64(awayGoals) / float64(valid))
		res.HomeWinRate = round1(float64(homeWins) / float64(valid) * 100)
		res.DrawRate = round1(float64(draws) / float64(valid) * 100)
		res.AwayWinRate = round1(float64(awayWins) / float64(valid) * 100)
	}
	res.HomeWins, res.Draws, res.AwayWins = homeWins, draws, awayWins

	// biggest wins and highest-scoring matches
	type scored struct {
		id          int
		diff, total int
	}
	var all []scored
	for _, id := range ids {
		m := &e.s.Matches[id]
		if !m.GoalsValid {
			continue
		}
		diff := m.HomeGoals - m.AwayGoals
		absDiff := diff
		if absDiff < 0 {
			absDiff = -absDiff
		}
		all = append(all, scored{id: id, diff: absDiff, total: m.HomeGoals + m.AwayGoals})
	}
	sort.SliceStable(all, func(i, j int) bool {
		if all[i].diff != all[j].diff {
			return all[i].diff > all[j].diff
		}
		return all[i].total > all[j].total
	})
	for i, s := range all {
		if i >= 5 {
			break
		}
		res.BiggestWins = append(res.BiggestWins, e.MatchViewFor(s.id))
	}
	sort.SliceStable(all, func(i, j int) bool { return all[i].total > all[j].total })
	for i, s := range all {
		if i >= 5 {
			break
		}
		res.HighestScoring = append(res.HighestScoring, e.MatchViewFor(s.id))
	}

	// top scoring teams
	bases := make([]string, 0, len(teams))
	for b := range teams {
		bases = append(bases, b)
	}
	sort.Slice(bases, func(i, j int) bool {
		ti, tj := teams[bases[i]], teams[bases[j]]
		if ti.gf != tj.gf {
			return ti.gf > tj.gf
		}
		return bases[i] < bases[j]
	})
	for i, b := range bases {
		if i >= 5 {
			break
		}
		t := teams[b]
		gpm := 0.0
		if t.n > 0 {
			gpm = round2(float64(t.gf) / float64(t.n))
		}
		display := displayFor(teamRaws[b])
		if display == "" {
			display = b
		}
		res.TopTeams = append(res.TopTeams, TeamGoalRecord{
			Team: display, Base: b, Matches: t.n,
			GoalsFor: t.gf, GoalsAgainst: t.ga, GoalsPerMatch: gpm,
		})
	}

	// Best home/away records within the scope (answers questions like
	// "which team has the best home record?"). A minimum sample size keeps
	// short scopes (e.g. a single cup round) from ranking noise.
	minVenue := 5
	if valid < 20 {
		minVenue = 2
	}
	res.BestHome = venueRanking(homeTabs, teamRaws, minVenue)
	res.BestAway = venueRanking(awayTabs, teamRaws, minVenue)
	if valid == 0 {
		res.Note = "No matches with valid scores matched the filters."
	}
	return res, nil
}

// ---------------------------------------------------------------------------
// Season comparison
// ---------------------------------------------------------------------------

// SeasonStats compares one season within a competition.
type SeasonStats struct {
	Season           int           `json:"season"`
	Source           string        `json:"source"`
	Matches          int           `json:"matches"`
	AvgGoalsPerMatch float64       `json:"avg_goals_per_match"`
	HomeWinRate      float64       `json:"home_win_rate"`
	DrawRate         float64       `json:"draw_rate"`
	AwayWinRate      float64       `json:"away_win_rate"`
	Champion         string        `json:"champion,omitempty"`
	ChampionPoints   int           `json:"champion_points,omitempty"`
	TopTeams         []StandingRow `json:"top_teams"`
}

// CompareSeasonsResult is the output of the compare_seasons tool.
type CompareSeasonsResult struct {
	Competition string        `json:"competition"`
	Display     string        `json:"display"`
	Seasons     []SeasonStats `json:"seasons"`
	Note        string        `json:"note,omitempty"`
}

// CompareSeasons contrasts two seasons of one competition (each computed
// from its primary source).
func (e *Engine) CompareSeasons(compRaw string, seasonA, seasonB int) (CompareSeasonsResult, error) {
	res := CompareSeasonsResult{}
	compID, ok := e.ResolveCompetition(compRaw)
	if !ok {
		return res, fmt.Errorf("unknown competition %q (available: %s)", compRaw, e.competitionList())
	}
	res.Competition, res.Display = compID, displayCompetition(compID)
	if IsCup(compID) {
		return res, fmt.Errorf("%s is a knockout cup; compare_seasons works for league competitions (use cup_summary per season for cups)", res.Display)
	}
	for _, season := range []int{seasonA, seasonB} {
		st := SeasonStats{Season: season}
		if season > 0 {
			source, _ := e.pickSource(compID, season)
			st.Source = source
			ids := e.s.MatchesFor(compID, season, source)
			valid, totalGoals, hw, dr, aw := 0, 0, 0, 0, 0
			for _, id := range ids {
				m := &e.s.Matches[id]
				if !m.GoalsValid {
					continue
				}
				valid++
				totalGoals += m.HomeGoals + m.AwayGoals
				switch m.Winner() {
				case "home":
					hw++
				case "away":
					aw++
				default:
					dr++
				}
			}
			st.Matches = valid
			if valid > 0 {
				st.AvgGoalsPerMatch = round2(float64(totalGoals) / float64(valid))
				st.HomeWinRate = round1(float64(hw) / float64(valid) * 100)
				st.DrawRate = round1(float64(dr) / float64(valid) * 100)
				st.AwayWinRate = round1(float64(aw) / float64(valid) * 100)
			}
			table, err := e.Standings(compID, strconv.Itoa(season))
			if err == nil && len(table.Rows) > 0 {
				st.Champion = table.Rows[0].Team
				st.ChampionPoints = table.Rows[0].Points
				if len(table.Rows) > 3 {
					st.TopTeams = table.Rows[:3]
				} else {
					st.TopTeams = table.Rows
				}
			}
		}
		res.Seasons = append(res.Seasons, st)
	}
	res.Note = "Each season is calculated from its primary source file; see league_standings for full tables and source notes."
	return res, nil
}
