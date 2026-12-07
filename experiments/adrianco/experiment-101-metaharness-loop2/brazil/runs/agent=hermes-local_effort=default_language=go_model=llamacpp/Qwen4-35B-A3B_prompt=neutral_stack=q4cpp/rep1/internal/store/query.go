package store

import (
	"fmt"
	"sort"
	"strings"
	"time"
)

// MatchFilter narrows a match search. Zero values mean "no constraint".
type MatchFilter struct {
	Team        string // either side (home or away)
	HomeTeam    string
	AwayTeam    string
	Competition string // user-supplied; normalized internally
	Season      int
	DateFrom    time.Time
	DateTo      time.Time
	FinalOnly   bool
	Round       string
	Stage       string
	Limit       int
	Order       string // "desc" (default, newest first) or "asc"
}

// SearchMatches returns matches matching the filter (including unplayed
// fixtures, which callers can mark) plus the total number of matches.
func (s *Store) SearchMatches(f MatchFilter) ([]Match, int, error) {
	var teamCanon, homeCanon, awayCanon string
	var err error
	if f.Team != "" {
		teamCanon, _, err = s.ResolveTeam(f.Team)
		if err != nil {
			return nil, 0, err
		}
	}
	if f.HomeTeam != "" {
		homeCanon, _, err = s.ResolveTeam(f.HomeTeam)
		if err != nil {
			return nil, 0, err
		}
	}
	if f.AwayTeam != "" {
		awayCanon, _, err = s.ResolveTeam(f.AwayTeam)
		if err != nil {
			return nil, 0, err
		}
	}
	comp := ""
	if f.Competition != "" {
		c, ok := NormalizeCompetition(f.Competition)
		if !ok {
			return nil, 0, fmt.Errorf("unknown competition %q (known: %s)",
				f.Competition, strings.Join(KnownCompetitions(), ", "))
		}
		comp = c
	}

	var result []Match
	for i := range s.Matches {
		m := &s.Matches[i]
		if teamCanon != "" && m.HomeTeam != teamCanon && m.AwayTeam != teamCanon {
			continue
		}
		if homeCanon != "" && m.HomeTeam != homeCanon {
			continue
		}
		if awayCanon != "" && m.AwayTeam != awayCanon {
			continue
		}
		if comp != "" && m.Competition != comp {
			continue
		}
		if f.Season > 0 && m.Season != f.Season {
			continue
		}
		if !f.DateFrom.IsZero() && (!m.HasDate || m.Date.Before(f.DateFrom)) {
			continue
		}
		if !f.DateTo.IsZero() && (!m.HasDate || m.Date.After(f.DateTo.Add(24*time.Hour))) {
			continue
		}
		if f.FinalOnly && !s.IsFinal(*m) {
			continue
		}
		if f.Round != "" && !strings.EqualFold(m.Round, f.Round) {
			continue
		}
		if f.Stage != "" && !strings.EqualFold(m.Stage, f.Stage) {
			continue
		}
		result = append(result, *m)
	}
	total := len(result)

	order := strings.ToLower(f.Order)
	sort.SliceStable(result, func(i, j int) bool {
		a, b := &result[i], &result[j]
		if order == "asc" {
			if a.HasDate != b.HasDate {
				return a.HasDate // dated matches first
			}
			if a.HasDate && b.HasDate && !a.Date.Equal(b.Date) {
				return a.Date.Before(b.Date)
			}
			return a.ID < b.ID
		}
		if a.HasDate != b.HasDate {
			return b.HasDate
		}
		if a.HasDate && b.HasDate && !a.Date.Equal(b.Date) {
			return a.Date.After(b.Date)
		}
		return a.ID > b.ID
	})

	limit := f.Limit
	if limit <= 0 {
		limit = 25
	}
	if limit > 500 {
		limit = 500
	}
	if len(result) > limit {
		result = result[:limit]
	}
	return result, total, nil
}

// Record is a team's win/draw/loss record over a set of matches.
type Record struct {
	Team                                                         string // display name
	Matches, Wins, Draws, Losses                                 int
	GoalsFor, GoalsAgainst                                       int
	HomeMatches, HomeWins, HomeDraws, HomeLosses, HomeGF, HomeGA int
	AwayMatches, AwayWins, AwayDraws, AwayLosses, AwayGF, AwayGA int
	Unplayed                                                     int
	WinRate                                                      float64
}

// TeamRecord computes a team's record (played matches only) optionally
// restricted to a season and/or competition.
func (s *Store) TeamRecord(teamQuery string, season int, compQuery string) (*Record, error) {
	canon, sugg, err := s.ResolveTeam(teamQuery)
	if err != nil {
		return nil, fmt.Errorf("%w%s", err, suggestionSuffix(sugg))
	}
	comp := ""
	if compQuery != "" {
		c, ok := NormalizeCompetition(compQuery)
		if !ok {
			return nil, fmt.Errorf("unknown competition %q", compQuery)
		}
		comp = c
	}
	r := &Record{Team: s.DisplayTeam(canon)}
	for _, i := range s.teamMatches[canon] {
		m := &s.Matches[i]
		if season > 0 && m.Season != season {
			continue
		}
		if comp != "" && m.Competition != comp {
			continue
		}
		if !m.Played {
			r.Unplayed++
			continue
		}
		isHome := m.HomeTeam == canon
		var gf, ga int
		switch {
		case isHome:
			gf, ga = m.HomeGoals, m.AwayGoals
		case m.AwayTeam == canon:
			gf, ga = m.AwayGoals, m.HomeGoals
		default:
			continue
		}
		r.Matches++
		r.GoalsFor += gf
		r.GoalsAgainst += ga
		result := "D"
		if gf > ga {
			result = "W"
			r.Wins++
		} else if gf < ga {
			result = "L"
			r.Losses++
		} else {
			r.Draws++
		}
		if isHome {
			r.HomeMatches++
			r.HomeGF += gf
			r.HomeGA += ga
			switch result {
			case "W":
				r.HomeWins++
			case "D":
				r.HomeDraws++
			case "L":
				r.HomeLosses++
			}
		} else {
			r.AwayMatches++
			r.AwayGF += gf
			r.AwayGA += ga
			switch result {
			case "W":
				r.AwayWins++
			case "D":
				r.AwayDraws++
			case "L":
				r.AwayLosses++
			}
		}
	}
	if r.Matches > 0 {
		r.WinRate = 100 * float64(r.Wins) / float64(r.Matches)
	}
	return r, nil
}

func suggestionSuffix(suggestions []string) string {
	if len(suggestions) == 0 {
		return ""
	}
	if len(suggestions) > 8 {
		suggestions = suggestions[:8]
	}
	return " (did you mean: " + strings.Join(suggestions, ", ") + "?)"
}

// H2H is the head-to-head record between two teams.
type H2H struct {
	TeamA, TeamB   string // display names
	TeamACanon     string // canonical keys (for derby annotation)
	TeamBCanon     string
	Matches        []Match // newest first (possibly truncated)
	TotalMeetings  int     // all meetings before truncation
	WinsA, WinsB   int
	Draws          int
	GoalsA, GoalsB int
	Unplayed       int
	LastMeeting    string // YYYY-MM-DD of most recent meeting, "" if none
	Competitions   map[string]int
}

// HeadToHead returns every match between two teams (in either order).
func (s *Store) HeadToHead(aQuery, bQuery, compQuery string, limit int) (*H2H, error) {
	aCanon, suggA, err := s.ResolveTeam(aQuery)
	if err != nil {
		return nil, fmt.Errorf("%w%s", err, suggestionSuffix(suggA))
	}
	bCanon, suggB, err := s.ResolveTeam(bQuery)
	if err != nil {
		return nil, fmt.Errorf("%w%s", err, suggestionSuffix(suggB))
	}
	if aCanon == bCanon {
		return nil, fmt.Errorf("please provide two different teams")
	}
	comp := ""
	if compQuery != "" {
		c, ok := NormalizeCompetition(compQuery)
		if !ok {
			return nil, fmt.Errorf("unknown competition %q", compQuery)
		}
		comp = c
	}
	h := &H2H{
		TeamA:        s.DisplayTeam(aCanon),
		TeamB:        s.DisplayTeam(bCanon),
		TeamACanon:   aCanon,
		TeamBCanon:   bCanon,
		Competitions: make(map[string]int),
	}
	var matches []Match
	for _, i := range s.teamMatches[aCanon] {
		m := &s.Matches[i]
		if m.HomeTeam != bCanon && m.AwayTeam != bCanon {
			continue
		}
		if comp != "" && m.Competition != comp {
			continue
		}
		matches = append(matches, *m)
	}
	sort.SliceStable(matches, func(i, j int) bool {
		a, b := &matches[i], &matches[j]
		if a.HasDate != b.HasDate {
			return b.HasDate
		}
		if a.HasDate && b.HasDate && !a.Date.Equal(b.Date) {
			return a.Date.After(b.Date)
		}
		return a.ID > b.ID
	})
	for _, m := range matches {
		if !m.Played {
			h.Unplayed++
			continue
		}
		h.Competitions[m.Competition]++
		if m.HasDate && h.LastMeeting == "" {
			h.LastMeeting = m.Date.Format("2006-01-02")
		}
		aIsHome := m.HomeTeam == aCanon
		var gfA, gfB int
		if aIsHome {
			gfA, gfB = m.HomeGoals, m.AwayGoals
		} else {
			gfA, gfB = m.AwayGoals, m.HomeGoals
		}
		h.GoalsA += gfA
		h.GoalsB += gfB
		switch {
		case gfA > gfB:
			h.WinsA++
		case gfB > gfA:
			h.WinsB++
		default:
			h.Draws++
		}
	}
	h.Matches = matches
	h.TotalMeetings = len(matches)
	if limit > 0 && len(h.Matches) > limit {
		h.Matches = h.Matches[:limit]
	}
	return h, nil
}

// StandingRow is one row of a league table.
type StandingRow struct {
	Pos                         int
	TeamCanonical               string // canonical team key
	Team                        string // display
	P, W, D, L, GF, GA, GD, Pts int
	Note                        string
}

// Table is a computed league table.
type Table struct {
	Competition    string
	Season         int
	Rows           []StandingRow
	Champion       string
	RelegationNote string
	MatchesUsed    int
}

// CupResult summarizes a knockout competition season (stages, finals, champion).
type CupResult struct {
	Competition  string
	Season       int
	Stages       []StageInfo
	Finals       []Match // chronological
	Champion     string
	ChampionNote string
}

// StageInfo counts matches at one stage/round.
type StageInfo struct {
	Name    string
	Matches int
}

// SeasonResult is the outcome of get_standings: a league table for league
// competitions, or a cup summary for knockout competitions.
type SeasonResult struct {
	Competition string
	Season      int
	Kind        string // "league" or "knockout"
	Table       *Table
	Cup         *CupResult
}

// GetSeasonResult computes standings (league) or cup outcome (knockout) for
// a competition and season.
func (s *Store) GetSeasonResult(compQuery string, season int) (*SeasonResult, error) {
	comp := CompBrasileirao
	if compQuery != "" {
		c, ok := NormalizeCompetition(compQuery)
		if !ok {
			return nil, fmt.Errorf("unknown competition %q (known: %s)",
				compQuery, strings.Join(KnownCompetitions(), ", "))
		}
		comp = c
	}
	if season <= 0 {
		// Default to the latest season with data for this competition.
		latest := 0
		for _, i := range s.compMatches[comp] {
			if y := s.Matches[i].Season; y > latest {
				latest = y
			}
		}
		if latest == 0 {
			return nil, fmt.Errorf("no data for %s in any season", comp)
		}
		season = latest
	}

	group := s.groupForCompetition(comp)
	if leagueGroup(group) {
		tbl, err := s.computeTable(comp, group, season)
		if err != nil {
			return nil, err
		}
		return &SeasonResult{Competition: comp, Season: season, Kind: "league", Table: tbl}, nil
	}
	cup := s.computeCupResult(comp, group, season)
	return &SeasonResult{Competition: comp, Season: season, Kind: "knockout", Cup: cup}, nil
}

func (s *Store) groupForCompetition(comp string) string {
	switch comp {
	case CompBrasileirao:
		return GroupBrasileirao
	case CompCopaDoBrasil:
		return GroupCup
	case CompLibertadores:
		return GroupLibertadores
	case CompSerieB:
		return GroupSerieB
	case CompSerieC:
		return GroupSerieC
	}
	return ""
}

// computeTable builds a league table from played matches of one group+season.
func (s *Store) computeTable(comp, group string, season int) (*Table, error) {
	type acc struct{ w, d, l, gf, ga int }
	table := make(map[string]*acc)
	used := 0
	for _, i := range s.compMatches[comp] {
		m := &s.Matches[i]
		if m.Season != season || !m.Played {
			continue
		}
		used++
		for _, side := range [2]struct {
			team   string
			gf, ga int
		}{
			{m.HomeTeam, m.HomeGoals, m.AwayGoals},
			{m.AwayTeam, m.AwayGoals, m.HomeGoals},
		} {
			if side.team == "" {
				continue
			}
			a := table[side.team]
			if a == nil {
				a = &acc{}
				table[side.team] = a
			}
			a.gf += side.gf
			a.ga += side.ga
			switch {
			case side.gf > side.ga:
				a.w++
			case side.gf == side.ga:
				a.d++
			default:
				a.l++
			}
		}
	}
	if len(table) == 0 {
		return nil, fmt.Errorf("no played matches for %s season %d", comp, season)
	}
	rows := make([]StandingRow, 0, len(table))
	for team, a := range table {
		p := a.w + a.d + a.l
		rows = append(rows, StandingRow{
			TeamCanonical: team,
			Team:          s.DisplayTeam(team),
			P:             p, W: a.w, D: a.d, L: a.l,
			GF: a.gf, GA: a.ga, GD: a.gf - a.ga,
			Pts: a.w*3 + a.d,
		})
	}
	// Brazilian tie-breakers: points, then wins, then goal difference, then
	// goals for, then name.
	sort.SliceStable(rows, func(i, j int) bool {
		x, y := &rows[i], &rows[j]
		if x.Pts != y.Pts {
			return x.Pts > y.Pts
		}
		if x.W != y.W {
			return x.W > y.W
		}
		if x.GD != y.GD {
			return x.GD > y.GD
		}
		if x.GF != y.GF {
			return x.GF > y.GF
		}
		return x.Team < y.Team
	})
	for i := range rows {
		rows[i].Pos = i + 1
	}
	tbl := &Table{Competition: comp, Season: season, Rows: rows, MatchesUsed: used}
	if len(rows) > 0 {
		tbl.Champion = rows[0].Team
	}
	// Relegation context: bottom four by convention, plus any team absent from
	// the following season's table (relegated or departed).
	if len(rows) >= 4 {
		tbl.RelegationNote = fmt.Sprintf("Relegation zone (bottom 4): %s",
			strings.Join(displayNamesOf(rows[len(rows)-4:]), ", "))
	}
	if next, err := s.teamsInSeason(group, season+1); err == nil && len(next) > 0 {
		var absent []string
		for _, row := range rows {
			canon := s.canonicalOfDisplay(row.Team)
			if canon != "" {
				if _, ok := next[canon]; !ok {
					absent = append(absent, row.Team)
				}
			}
		}
		if len(absent) > 0 {
			tbl.RelegationNote += fmt.Sprintf("; not in %d %s data (relegated or departed): %s",
				season+1, comp, strings.Join(absent, ", "))
		}
	}
	return tbl, nil
}

func displayNamesOf(rows []StandingRow) []string {
	out := make([]string, len(rows))
	for i, r := range rows {
		out[i] = r.Team
	}
	return out
}

// teamsInSeason returns the set of canonical teams appearing in a group+season.
func (s *Store) teamsInSeason(group string, season int) (map[string]bool, error) {
	out := make(map[string]bool)
	found := false
	for _, i := range s.seasonMatches[season] {
		m := &s.Matches[i]
		if m.Group != group {
			continue
		}
		found = true
		if m.HomeTeam != "" {
			out[m.HomeTeam] = true
		}
		if m.AwayTeam != "" {
			out[m.AwayTeam] = true
		}
	}
	if !found {
		return nil, fmt.Errorf("no data")
	}
	return out, nil
}

// canonicalOfDisplay reverses DisplayTeam for table annotations.
func (s *Store) canonicalOfDisplay(display string) string {
	for team := range s.teamMatches {
		if s.DisplayTeam(team) == display {
			return team
		}
	}
	return ""
}

// computeCupResult summarizes a knockout season: stage counts, finals and the
// champion (aggregate score over two legs, away-goals tie-break; the data
// does not include penalty shootouts).
func (s *Store) computeCupResult(comp, group string, season int) *CupResult {
	cup := &CupResult{Competition: comp, Season: season}
	stageOrder := []string{"first round", "second round", "third round", "fourth round",
		"round of 16", "quarterfinals", "semifinals", "final"}
	stageCounts := make(map[string]int)
	var finals []Match
	for _, i := range s.compMatches[comp] {
		m := &s.Matches[i]
		if m.Season != season {
			continue
		}
		name := m.Stage
		if name == "" && m.Round != "" {
			name = "round " + m.Round
		}
		if name == "" {
			name = "unknown"
		}
		stageCounts[name]++
		if s.IsFinal(*m) {
			finals = append(finals, *m)
		}
	}
	keys := make([]string, 0, len(stageCounts))
	for k := range stageCounts {
		keys = append(keys, k)
	}
	sort.Slice(keys, func(i, j int) bool {
		ri, rj := stageRank(keys[i], stageOrder), stageRank(keys[j], stageOrder)
		if ri != rj {
			return ri < rj
		}
		return keys[i] < keys[j]
	})
	for _, k := range keys {
		cup.Stages = append(cup.Stages, StageInfo{Name: k, Matches: stageCounts[k]})
	}
	sort.SliceStable(finals, func(i, j int) bool {
		a, b := &finals[i], &finals[j]
		if a.HasDate != b.HasDate {
			return a.HasDate
		}
		return a.Date.Before(b.Date)
	})
	cup.Finals = finals
	if len(finals) == 0 {
		cup.ChampionNote = "no final in the dataset for this season"
		return cup
	}
	// Aggregate over legs.
	type side struct{ goals, awayGoals int }
	agg := make(map[string]*side)
	teamOf := func(m Match, home bool) string {
		if home {
			return m.HomeTeam
		}
		return m.AwayTeam
	}
	for _, m := range finals {
		if !m.Played {
			continue
		}
		h, a := teamOf(m, true), teamOf(m, false)
		if agg[h] == nil {
			agg[h] = &side{}
		}
		if agg[a] == nil {
			agg[a] = &side{}
		}
		agg[h].goals += m.HomeGoals
		agg[a].goals += m.AwayGoals
		agg[a].awayGoals += m.HomeGoals // goals scored at the opponent's ground
		agg[h].awayGoals += m.AwayGoals
	}
	if len(agg) == 0 {
		cup.ChampionNote = "final(s) in the dataset have no result"
		return cup
	}
	teams := make([]string, 0, len(agg))
	for t := range agg {
		teams = append(teams, t)
	}
	sort.Slice(teams, func(i, j int) bool {
		x, y := agg[teams[i]], agg[teams[j]]
		if x.goals != y.goals {
			return x.goals > y.goals
		}
		return x.awayGoals > y.awayGoals
	})
	winner, runner := teams[0], teams[1]
	if len(teams) == 1 {
		cup.Champion = s.DisplayTeam(winner)
		cup.ChampionNote = "won the single-leg final"
		return cup
	}
	if agg[winner].goals == agg[runner].goals && agg[winner].awayGoals == agg[runner].awayGoals {
		cup.Champion = ""
		cup.ChampionNote = fmt.Sprintf("aggregate tied (%d-%d) with equal away goals; champion decided by away goals rule or penalties, which the dataset does not record — see the final legs",
			agg[winner].goals, agg[runner].goals)
		return cup
	}
	cup.Champion = s.DisplayTeam(winner)
	cup.ChampionNote = fmt.Sprintf("won the final %d-%d on aggregate (%s vs %s)",
		agg[winner].goals, agg[runner].goals, s.DisplayTeam(winner), s.DisplayTeam(runner))
	return cup
}

func stageRank(name string, order []string) int {
	for i, o := range order {
		if strings.EqualFold(name, o) {
			return i
		}
	}
	return len(order)
}

// TeamGoals pairs a team with goals scored.
type TeamGoals struct {
	Team    string
	Goals   int
	Matches int
}

// SideBest describes the best home (or away) team by win rate.
type SideBest struct {
	Team    string
	P, W    int
	WinRate float64
}

// Summary aggregates statistics over a set of matches.
type Summary struct {
	Competition string // "" = all
	Season      int    // 0 = all
	Scope       string
	Matches     int
	Played      int
	TotalGoals  int
	AvgGoals    float64
	HomeWins    int
	Draws       int
	AwayWins    int
	HomeWinRate float64
	TopAttacks  []TeamGoals
	BestHome    *SideBest
	BestAway    *SideBest
	BiggestWins []Match
	Team        string // when a team filter was applied
	TeamTrend   []TrendRow
}

// TrendRow is one season of a team's record (for team-filtered summaries).
type TrendRow struct {
	Season                       int
	Matches, Wins, Draws, Losses int
	GoalsFor, GoalsAgainst       int
}

// LeagueSummary computes aggregate statistics, optionally restricted to a
// competition, season and/or team. When a team is given, a per-season trend
// for that team is included.
func (s *Store) LeagueSummary(compQuery string, season int, teamQuery string) (*Summary, error) {
	comp := ""
	if compQuery != "" {
		c, ok := NormalizeCompetition(compQuery)
		if !ok {
			return nil, fmt.Errorf("unknown competition %q (known: %s)",
				compQuery, strings.Join(KnownCompetitions(), ", "))
		}
		comp = c
	}
	teamCanon := ""
	if teamQuery != "" {
		c, sugg, err := s.ResolveTeam(teamQuery)
		if err != nil {
			return nil, fmt.Errorf("%w%s", err, suggestionSuffix(sugg))
		}
		teamCanon = c
	}

	sum := &Summary{Competition: comp, Season: season}
	if comp != "" {
		sum.Scope = comp
	} else {
		sum.Scope = "all competitions"
	}
	if season > 0 {
		sum.Scope += fmt.Sprintf(", %d", season)
	}
	if teamCanon != "" {
		sum.Team = s.DisplayTeam(teamCanon)
		sum.Scope += ", team: " + sum.Team
	}

	// Per-team accumulation for top attacks / best home & away.
	type acc struct{ goals, matches, wins, homeP, homeW, awayP, awayW int }
	type trendAcc struct{ p, w, d, l, gf, ga int }
	teamAcc := make(map[string]*acc)
	teamTrendAcc := make(map[int]*trendAcc) // season -> team-filtered trend
	biggest := make([]Match, 0)

	for i := range s.Matches {
		m := &s.Matches[i]
		if comp != "" && m.Competition != comp {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if teamCanon != "" && m.HomeTeam != teamCanon && m.AwayTeam != teamCanon {
			continue
		}
		sum.Matches++
		if !m.Played {
			continue
		}
		sum.Played++
		sum.TotalGoals += m.HomeGoals + m.AwayGoals
		if m.HomeGoals > m.AwayGoals {
			sum.HomeWins++
		} else if m.HomeGoals == m.AwayGoals {
			sum.Draws++
		} else {
			sum.AwayWins++
		}

		// Team accumulation (both teams, even when a team filter is set — the
		// attack/best-side sections stay dataset-wide for context).
		for _, side := range [2]struct {
			team   string
			gf, ga int
			isHome bool
		}{
			{m.HomeTeam, m.HomeGoals, m.AwayGoals, true},
			{m.AwayTeam, m.AwayGoals, m.HomeGoals, false},
		} {
			if side.team == "" {
				continue
			}
			a := teamAcc[side.team]
			if a == nil {
				a = &acc{}
				teamAcc[side.team] = a
			}
			a.goals += side.gf
			a.matches++
			won := side.gf > side.ga
			drawn := side.gf == side.ga
			if won {
				a.wins++
			}
			if side.isHome {
				a.homeP++
				if won {
					a.homeW++
				}
			} else {
				a.awayP++
				if won {
					a.awayW++
				}
			}
			if teamCanon != "" && side.team == teamCanon && m.Season > 0 {
				sa := teamTrendAcc[m.Season]
				if sa == nil {
					sa = &trendAcc{}
					teamTrendAcc[m.Season] = sa
				}
				sa.p++
				sa.gf += side.gf
				sa.ga += side.ga
				switch {
				case won:
					sa.w++
				case drawn:
					sa.d++
				default:
					sa.l++
				}
			}
		}

		// Biggest wins pool: keep matches with a large margin.
		margin := m.HomeGoals - m.AwayGoals
		if margin < 0 {
			margin = -margin
		}
		if margin >= 4 {
			biggest = append(biggest, *m)
		}
	}

	if sum.Played > 0 {
		sum.AvgGoals = float64(sum.TotalGoals) / float64(sum.Played)
		sum.HomeWinRate = 100 * float64(sum.HomeWins) / float64(sum.Played)
	}

	// Top attacks (dataset-wide context).
	attacks := make([]TeamGoals, 0, len(teamAcc))
	for team, a := range teamAcc {
		attacks = append(attacks, TeamGoals{Team: s.DisplayTeam(team), Goals: a.goals, Matches: a.matches})
	}
	sort.Slice(attacks, func(i, j int) bool {
		if attacks[i].Goals != attacks[j].Goals {
			return attacks[i].Goals > attacks[j].Goals
		}
		return attacks[i].Team < attacks[j].Team
	})
	if len(attacks) > 5 {
		attacks = attacks[:5]
	}
	sum.TopAttacks = attacks

	// Best home / away by win rate (min 5 games).
	var bestHome, bestAway *SideBest
	for team, a := range teamAcc {
		if a.homeP >= 5 {
			rate := 100 * float64(a.homeW) / float64(a.homeP)
			if bestHome == nil || rate > bestHome.WinRate ||
				(rate == bestHome.WinRate && a.homeW > bestHome.W) {
				bestHome = &SideBest{Team: s.DisplayTeam(team), P: a.homeP, W: a.homeW, WinRate: rate}
			}
		}
		if a.awayP >= 5 {
			rate := 100 * float64(a.awayW) / float64(a.awayP)
			if bestAway == nil || rate > bestAway.WinRate ||
				(rate == bestAway.WinRate && a.awayW > bestAway.W) {
				bestAway = &SideBest{Team: s.DisplayTeam(team), P: a.awayP, W: a.awayW, WinRate: rate}
			}
		}
	}
	sum.BestHome, sum.BestAway = bestHome, bestAway

	// Biggest wins: sort by margin, then total goals, then date.
	sort.SliceStable(biggest, func(i, j int) bool {
		mi, mj := &biggest[i], &biggest[j]
		margi := mi.HomeGoals - mi.AwayGoals
		if margi < 0 {
			margi = -margi
		}
		margj := mj.HomeGoals - mj.AwayGoals
		if margj < 0 {
			margj = -margj
		}
		if margi != margj {
			return margi > margj
		}
		toti := mi.HomeGoals + mi.AwayGoals
		totj := mj.HomeGoals + mj.AwayGoals
		if toti != totj {
			return toti > totj
		}
		if mi.HasDate != mj.HasDate {
			return mi.HasDate
		}
		return mi.Date.Before(mj.Date)
	})
	if len(biggest) > 5 {
		biggest = biggest[:5]
	}
	sum.BiggestWins = biggest

	// Team trend by season.
	if teamCanon != "" && len(teamTrendAcc) > 0 {
		years := make([]int, 0, len(teamTrendAcc))
		for y := range teamTrendAcc {
			years = append(years, y)
		}
		sort.Ints(years)
		for _, y := range years {
			a := teamTrendAcc[y]
			sum.TeamTrend = append(sum.TeamTrend, TrendRow{
				Season: y, Matches: a.p, Wins: a.w, Draws: a.d, Losses: a.l,
				GoalsFor: a.gf, GoalsAgainst: a.ga,
			})
		}
	}
	return sum, nil
}

// CompInfo describes one competition's coverage.
type CompInfo struct {
	Name      string
	Sources   []string
	Matches   int
	Played    int
	MinSeason int
	MaxSeason int
}

// ListCompetitions returns coverage information for every competition.
func (s *Store) ListCompetitions() []CompInfo {
	var out []CompInfo
	for _, comp := range s.AllCompetitions() {
		info := CompInfo{Name: comp, MinSeason: 0, MaxSeason: 0}
		sourceSet := make(map[string]bool)
		idxs := s.compMatches[comp]
		for _, i := range idxs {
			m := &s.Matches[i]
			info.Matches++
			if m.Played {
				info.Played++
			}
			if !sourceSet[m.SourceFile] {
				sourceSet[m.SourceFile] = true
				info.Sources = append(info.Sources, m.SourceFile)
			}
			if m.Season > 0 {
				if info.MinSeason == 0 || m.Season < info.MinSeason {
					info.MinSeason = m.Season
				}
				if m.Season > info.MaxSeason {
					info.MaxSeason = m.Season
				}
			}
		}
		sort.Strings(info.Sources)
		out = append(out, info)
	}
	return out
}

// DerbyPair is a traditional rivalry.
type DerbyPair struct {
	A     string // canonical team key
	B     string
	Label string
	Short string // nickname used in head-to-head headers, e.g. "Fla-Flu derby"
}

// derbyPairs lists traditional Brazilian rivalries. Nicknames are given only
// where they are well established; others get a descriptive label.
var derbyPairs = []DerbyPair{
	{"flamengo", "fluminense", "Fla-Flu (Rio de Janeiro)", "Fla-Flu derby"},
	{"flamengo", "vasco da gama", "Clássico dos Milhões (Rio de Janeiro)", "Clássico dos Milhões"},
	{"fluminense", "vasco da gama", "Rio de Janeiro derby", "Rio derby"},
	{"flamengo", "botafogo-rj", "Rio de Janeiro derby", "Rio derby"},
	{"fluminense", "botafogo-rj", "Rio de Janeiro derby", "Rio derby"},
	{"vasco da gama", "botafogo-rj", "Rio de Janeiro derby", "Rio derby"},
	{"gremio", "internacional", "Gre-Nal (Porto Alegre)", "Gre-Nal"},
	{"corinthians", "sao paulo", "São Paulo derby", "São Paulo derby"},
	{"corinthians", "palmeiras", "São Paulo derby", "São Paulo derby"},
	{"sao paulo", "palmeiras", "São Paulo derby", "São Paulo derby"},
	{"palmeiras", "santos", "São Paulo state derby", "Palmeiras x Santos"},
	{"bahia", "vitoria", "Ba-Vi (Bahia)", "Ba-Vi"},
	{"ceara", "fortaleza", "Nordeste derby", "Nordeste derby"},
	{"goias", "atletico-go", "Goiás derby", "Goiás derby"},
	{"coritiba", "atletico-pr", "Paraná derby", "Paraná derby"},
}

// DerbyAnnotation returns the rivalry nickname for a pair of canonical team
// keys ("" when they are not traditional rivals). Used to annotate
// head-to-head headers, e.g. "Flamengo vs Fluminense (Fla-Flu derby):".
func (s *Store) DerbyAnnotation(a, b string) string {
	key := pairKeyFor(a, b)
	for _, p := range derbyPairs {
		if pairKeyFor(p.A, p.B) == key {
			return p.Short
		}
	}
	return ""
}

// DerbyMatch is a derby fixture with its rivalry label.
type DerbyMatch struct {
	Match Match
	Label string
}

// DerbyMatches returns fixtures between traditional rivals, newest first.
func (s *Store) DerbyMatches(season int, compQuery string, limit int) ([]DerbyMatch, error) {
	comp := ""
	if compQuery != "" {
		c, ok := NormalizeCompetition(compQuery)
		if !ok {
			return nil, fmt.Errorf("unknown competition %q", compQuery)
		}
		comp = c
	}
	pairIndex := make(map[string]DerbyPair, len(derbyPairs))
	for _, p := range derbyPairs {
		pairIndex[pairKeyFor(p.A, p.B)] = p
	}
	var out []DerbyMatch
	for i := range s.Matches {
		m := &s.Matches[i]
		p, ok := pairIndex[pairKeyFor(m.HomeTeam, m.AwayTeam)]
		if !ok {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if comp != "" && m.Competition != comp {
			continue
		}
		out = append(out, DerbyMatch{Match: *m, Label: p.Label})
	}
	sort.SliceStable(out, func(i, j int) bool {
		a, b := &out[i].Match, &out[j].Match
		if a.HasDate != b.HasDate {
			return b.HasDate
		}
		if a.HasDate && b.HasDate && !a.Date.Equal(b.Date) {
			return a.Date.After(b.Date)
		}
		return a.ID > b.ID
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out, nil
}

func pairKeyFor(a, b string) string {
	if a > b {
		a, b = b, a
	}
	return a + "|" + b
}
