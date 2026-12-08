package store

import (
	"errors"
	"fmt"
	"sort"
	"strings"
)

// datasetAliases maps user-supplied dataset arguments onto dataset IDs.
var datasetAliases = map[string]string{
	DatasetBrasileirao:               DatasetBrasileirao,
	"brasileirao_serie_a":            DatasetBrasileirao,
	"serie_a":                        DatasetBrasileirao,
	"seriea":                         DatasetBrasileirao,
	"brasileirao_matches.csv":        DatasetBrasileirao,
	DatasetCopaDoBrasil:              DatasetCopaDoBrasil,
	"copa_do_brasil_matches.csv":     DatasetCopaDoBrasil,
	"copa":                           DatasetCopaDoBrasil,
	"cup":                            DatasetCopaDoBrasil,
	DatasetLibertadores:              DatasetLibertadores,
	"copa_libertadores":              DatasetLibertadores,
	"lib":                            DatasetLibertadores,
	"libertadores_matches.csv":       DatasetLibertadores,
	DatasetBRFootball:                DatasetBRFootball,
	"br_football_dataset.csv":        DatasetBRFootball,
	"brfootball":                     DatasetBRFootball,
	"extended":                       DatasetBRFootball,
	"br":                             DatasetBRFootball,
	DatasetHistorico:                 DatasetHistorico,
	"historical":                     DatasetHistorico,
	"novo_campeonato_brasileiro.csv": DatasetHistorico,
	"campeonato_brasileiro":          DatasetHistorico,
}

// ResolveDataset maps a (competition, dataset) pair onto a single dataset
// ID. An explicit dataset argument wins (after alias resolution);
// otherwise the dataset is inferred from the competition. An error is
// returned when neither identifies exactly one source — aggregated views
// such as standings must not silently mix overlapping datasets.
func ResolveDataset(competition, dataset string) (string, error) {
	if d := strings.TrimSpace(dataset); d != "" {
		// Normalise hyphens so CSV file names ("BR-Football-Dataset.csv")
		// and id-style aliases ("br_football") resolve identically.
		key := strings.ReplaceAll(foldLower(d), "-", "_")
		if id, ok := datasetAliases[key]; ok {
			return id, nil
		}
		return "", fmt.Errorf("unknown dataset %q (valid: %s)", d, strings.Join(KnownDatasets(), ", "))
	}
	c := foldLower(competition)
	switch {
	case c == "":
		return "", errors.New("specify a dataset or a competition to identify the source")
	case strings.Contains(c, "libertadores"):
		return DatasetLibertadores, nil
	case strings.Contains(c, "copa do brasil"):
		return DatasetCopaDoBrasil, nil
	case strings.Contains(c, "histor"):
		return DatasetHistorico, nil
	case strings.Contains(c, "serie b"), strings.Contains(c, "serie c"):
		return DatasetBRFootball, nil
	case strings.Contains(c, "serie a"), strings.Contains(c, "brasileirao"),
		strings.Contains(c, "brasileiro"):
		return DatasetBrasileirao, nil
	default:
		return "", fmt.Errorf("cannot infer a single dataset from competition %q; pass dataset explicitly", competition)
	}
}

// KnownDatasets lists the match dataset IDs in load order.
func KnownDatasets() []string {
	return []string{DatasetBrasileirao, DatasetCopaDoBrasil, DatasetLibertadores,
		DatasetBRFootball, DatasetHistorico}
}

// sortMatchesDesc orders matches newest-first; matches without a
// parseable date go last, preserving load order within equal dates.
func sortMatchesDesc(ms []Match) {
	sort.SliceStable(ms, func(i, j int) bool {
		a, b := ms[i].Date, ms[j].Date
		if a == b {
			return false
		}
		if a == "" {
			return false
		}
		if b == "" {
			return true
		}
		return a > b
	})
}

func limitOrDefault(n, def, max int) int {
	if n <= 0 {
		n = def
	}
	if n > max {
		n = max
	}
	return n
}

// matchesFilter reports whether m satisfies every active filter clause.
func (s *Store) matchesFilter(m *Match, f MatchFilter, teamRef, oppRef TeamRef, hasTeam, hasOpp bool) bool {
	if f.Dataset != "" && m.Dataset != f.Dataset {
		return false
	}
	if f.Competition != "" && !CompetitionMatches(m.Competition, f.Competition) {
		return false
	}
	if f.Season > 0 && m.Season != f.Season {
		return false
	}
	if f.DateFrom != "" || f.DateTo != "" {
		if m.Date == "" {
			return false // cannot place an undated match in a range
		}
		if f.DateFrom != "" && m.Date < f.DateFrom {
			return false
		}
		if f.DateTo != "" && m.Date > f.DateTo {
			return false
		}
	}
	if f.Round != "" && foldLower(m.Round) != foldLower(f.Round) {
		return false
	}
	if f.Stage != "" && foldLower(m.Stage) != foldLower(f.Stage) {
		return false
	}
	if hasTeam {
		home := teamRef.Matches(m.Home)
		away := teamRef.Matches(m.Away)
		if !(home || away) {
			return false
		}
		switch f.Venue {
		case "home":
			if !home {
				return false
			}
		case "away":
			if !away {
				return false
			}
		}
		if hasOpp {
			paired := (teamRef.Matches(m.Home) && oppRef.Matches(m.Away)) ||
				(teamRef.Matches(m.Away) && oppRef.Matches(m.Home))
			if !paired {
				return false
			}
		}
		return true
	}
	if hasOpp {
		// Opponent without team: behave as a plain team filter.
		return oppRef.Matches(m.Home) || oppRef.Matches(m.Away)
	}
	return true
}

// SearchMatches returns matches satisfying the filter, newest first,
// together with the total number of matches satisfying it (before the
// limit is applied).
func (s *Store) SearchMatches(f MatchFilter) ([]Match, int) {
	var teamRef, oppRef TeamRef
	hasTeam, hasOpp := false, false
	if strings.TrimSpace(f.Team) != "" {
		teamRef = NormalizeTeam(f.Team)
		hasTeam = teamRef.Base != ""
	}
	if strings.TrimSpace(f.Opponent) != "" {
		oppRef = NormalizeTeam(f.Opponent)
		hasOpp = oppRef.Base != ""
	}

	out := make([]Match, 0, 64)
	total := 0
	for i := range s.Matches {
		m := &s.Matches[i]
		if !s.matchesFilter(m, f, teamRef, oppRef, hasTeam, hasOpp) {
			continue
		}
		total++
		out = append(out, *m)
	}
	sortMatchesDesc(out)
	limit := limitOrDefault(f.Limit, 50, 500)
	if len(out) > limit {
		out = out[:limit]
	}
	return out, total
}

// HeadToHead returns the all-time (or filtered) record between two clubs
// from TeamA's perspective, plus the most recent meetings. Matches with
// missing scores are counted in NoScore and excluded from W/D/L.
func (s *Store) HeadToHead(q H2HQuery) (H2HResult, error) {
	a := NormalizeTeam(q.TeamA)
	b := NormalizeTeam(q.TeamB)
	if a.Base == "" || b.Base == "" {
		return H2HResult{}, errors.New("team_a and team_b are required")
	}
	if a.Base == b.Base && a.Qual == b.Qual {
		return H2HResult{}, fmt.Errorf("team_a and team_b must differ (both normalized to %s)", a)
	}
	res := H2HResult{TeamA: a, TeamB: b, Perspective: "team_a"}
	recent := make([]Match, 0, 32)
	limit := limitOrDefault(q.Limit, 20, 200)

	for i := range s.Matches {
		m := &s.Matches[i]
		if q.Dataset != "" && m.Dataset != q.Dataset {
			continue
		}
		if q.Season > 0 && m.Season != q.Season {
			continue
		}
		aHome := a.Matches(m.Home) && b.Matches(m.Away)
		bHome := b.Matches(m.Home) && a.Matches(m.Away)
		if !aHome && !bHome {
			continue
		}
		res.Total++
		recent = append(recent, *m)
		if m.HomeGoals == nil || m.AwayGoals == nil {
			res.NoScore++
			continue
		}
		var aGoals, bGoals int
		if aHome {
			aGoals, bGoals = *m.HomeGoals, *m.AwayGoals
		} else {
			aGoals, bGoals = *m.AwayGoals, *m.HomeGoals
		}
		switch {
		case aGoals > bGoals:
			res.WinsA++
		case aGoals == bGoals:
			res.Draws++
		default:
			res.WinsB++
		}
	}
	sortMatchesDesc(recent)
	if len(recent) > limit {
		recent = recent[:limit]
	}
	res.Recent = recent
	return res, nil
}

// TeamStats computes the record of one club, optionally restricted by
// competition, dataset, season and venue, with per-competition and
// per-season breakdowns.
func (s *Store) TeamStats(q TeamStatsQuery) (TeamStatsResult, error) {
	ref := NormalizeTeam(q.Team)
	if ref.Base == "" {
		return TeamStatsResult{}, errors.New("team is required")
	}
	res := TeamStatsResult{
		Query: ref, Venue: q.Venue, Season: q.Season, Competition: q.Competition,
		ByCompetition: map[string]Record{},
	}
	seasonRecs := map[int]*Record{}

	for i := range s.Matches {
		m := &s.Matches[i]
		if q.Dataset != "" && m.Dataset != q.Dataset {
			continue
		}
		if q.Competition != "" && !CompetitionMatches(m.Competition, q.Competition) {
			continue
		}
		if q.Season > 0 && m.Season != q.Season {
			continue
		}
		isHome := ref.Matches(m.Home)
		isAway := ref.Matches(m.Away)
		if !isHome && !isAway {
			continue
		}
		if q.Venue == "home" && !isHome {
			continue
		}
		if q.Venue == "away" && !isAway {
			continue
		}
		if m.HomeGoals == nil || m.AwayGoals == nil {
			res.SkippedNoScore++
			continue
		}
		var my, opp int
		if isHome {
			my, opp = *m.HomeGoals, *m.AwayGoals
		} else {
			my, opp = *m.AwayGoals, *m.HomeGoals
		}
		accumulate(&res.Record, my, opp)

		comp := res.ByCompetition[m.Competition]
		accumulate(&comp, my, opp)
		res.ByCompetition[m.Competition] = comp

		if m.Season > 0 {
			sr, ok := seasonRecs[m.Season]
			if !ok {
				sr = &Record{}
				seasonRecs[m.Season] = sr
			}
			accumulate(sr, my, opp)
		}
	}

	for season, rec := range seasonRecs {
		res.BySeason = append(res.BySeason, SeasonRecord{Season: season, Record: *rec})
	}
	sort.Slice(res.BySeason, func(i, j int) bool { return res.BySeason[i].Season > res.BySeason[j].Season })
	return res, nil
}

func accumulate(r *Record, goalsFor, goalsAgainst int) {
	r.Matches++
	r.GoalsFor += goalsFor
	r.GoalsAgainst += goalsAgainst
	switch {
	case goalsFor > goalsAgainst:
		r.Wins++
	case goalsFor == goalsAgainst:
		r.Draws++
	default:
		r.Losses++
	}
}

// Standings calculates a league table for one competition/season from a
// single dataset. The dataset must resolve to exactly one source so that
// overlapping datasets are never mixed into one table.
func (s *Store) Standings(competition string, season int, dataset string) ([]StandingRow, string, error) {
	if season <= 0 {
		return nil, "", errors.New("season is required (e.g. 2019)")
	}
	ds, err := ResolveDataset(competition, dataset)
	if err != nil {
		return nil, "", err
	}
	if err := s.checkSeasonCoverage(ds, season); err != nil {
		return nil, "", err
	}
	type acc struct {
		ref TeamRef
		rec Record
	}
	byKey := map[TeamRef]*acc{}
	order := []TeamRef{}

	for i := range s.Matches {
		m := &s.Matches[i]
		if m.Dataset != ds {
			continue
		}
		if !CompetitionMatches(m.Competition, competition) {
			continue
		}
		if m.Season != season {
			continue
		}
		if m.HomeGoals == nil || m.AwayGoals == nil {
			continue
		}
		for _, side := range []struct {
			own, other TeamRef
			hg, ag     *int
		}{
			{m.Home, m.Away, m.HomeGoals, m.AwayGoals},
			{m.Away, m.Home, m.AwayGoals, m.HomeGoals},
		} {
			a, ok := byKey[side.own]
			if !ok {
				a = &acc{ref: side.own}
				byKey[side.own] = a
				order = append(order, side.own)
			}
			accumulate(&a.rec, *side.hg, *side.ag)
		}
	}

	rows := make([]StandingRow, 0, len(order))
	for _, ref := range order {
		a := byKey[ref]
		rows = append(rows, StandingRow{
			Team:         s.DisplayName(ref),
			Key:          ref.Base,
			Qualifier:    ref.Qual,
			Played:       a.rec.Matches,
			Wins:         a.rec.Wins,
			Draws:        a.rec.Draws,
			Losses:       a.rec.Losses,
			GoalsFor:     a.rec.GoalsFor,
			GoalsAgainst: a.rec.GoalsAgainst,
			GoalDiff:     a.rec.GoalsFor - a.rec.GoalsAgainst,
			Points:       a.rec.Wins*3 + a.rec.Draws,
		})
	}
	sort.SliceStable(rows, func(i, j int) bool {
		x, y := rows[i], rows[j]
		if x.Points != y.Points {
			return x.Points > y.Points
		}
		if x.GoalDiff != y.GoalDiff {
			return x.GoalDiff > y.GoalDiff
		}
		if x.GoalsFor != y.GoalsFor {
			return x.GoalsFor > y.GoalsFor
		}
		if x.Wins != y.Wins {
			return x.Wins > y.Wins
		}
		return x.Team < y.Team
	})
	for i := range rows {
		rows[i].Rank = i + 1
	}
	return rows, ds, nil
}

// AggregateStats computes summary statistics over the filtered match set.
func (s *Store) AggregateStats(competition, dataset string, season int) (AggregateStats, error) {
	if dataset != "" {
		if _, err := ResolveDataset("", dataset); err != nil {
			return AggregateStats{}, err
		}
	}
	var stats AggregateStats
	homeGames := map[TeamRef][2]int{} // [wins, games] at home
	awayGames := map[TeamRef][2]int{} // [wins, games] away
	type bigWin struct {
		m      Match
		margin int
	}
	var best bigWin
	haveBest := false

	for i := range s.Matches {
		m := &s.Matches[i]
		if dataset != "" && m.Dataset != dataset {
			continue
		}
		if competition != "" && !CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		stats.TotalMatches++
		if m.Date != "" {
			if stats.DateFrom == "" || m.Date < stats.DateFrom {
				stats.DateFrom = m.Date
			}
			if stats.DateTo == "" || m.Date > stats.DateTo {
				stats.DateTo = m.Date
			}
		}
		if m.Season > 0 && !containsInt(stats.Seasons, m.Season) {
			stats.Seasons = append(stats.Seasons, m.Season)
		}
		if m.HomeGoals == nil || m.AwayGoals == nil {
			stats.WithoutScore++
			continue
		}
		stats.WithScore++
		hg, ag := *m.HomeGoals, *m.AwayGoals
		stats.TotalGoals += hg + ag
		switch {
		case hg > ag:
			stats.HomeWins++
		case hg == ag:
			stats.Draws++
		default:
			stats.AwayWins++
		}
		g := homeGames[m.Home]
		g[1]++
		if hg > ag {
			g[0]++
		}
		homeGames[m.Home] = g
		ag2 := awayGames[m.Away]
		ag2[1]++
		if ag > hg {
			ag2[0]++
		}
		awayGames[m.Away] = ag2

		margin := abs(hg - ag)
		if !haveBest || margin > best.margin {
			w := *m
			best = bigWin{m: w, margin: margin}
			haveBest = true
		}
	}
	sort.Ints(stats.Seasons)
	if stats.WithScore > 0 {
		stats.AverageGoalsPerMatch = round2(float64(stats.TotalGoals) / float64(stats.WithScore))
		stats.HomeWinRatePct = round1(float64(stats.HomeWins) / float64(stats.WithScore) * 100)
		stats.DrawRatePct = round1(float64(stats.Draws) / float64(stats.WithScore) * 100)
		stats.AwayWinRatePct = round1(float64(stats.AwayWins) / float64(stats.WithScore) * 100)
	}
	if haveBest {
		w := best.m
		stats.BiggestWin = &w
	}

	stats.BestHomeTeams = topVenueRecords(homeGames, s.DisplayName)
	stats.BestAwayTeams = topVenueRecords(awayGames, s.DisplayName)
	return stats, nil
}

// topVenueRecords ranks clubs by win rate at one venue (minimum 20
// games), returning at most five entries.
func topVenueRecords(games map[TeamRef][2]int, displayName func(TeamRef) string) []TeamVenueRecord {
	type venueRec struct {
		ref  TeamRef
		w, n int
	}
	var recs []venueRec
	for ref, g := range games {
		if g[1] >= 20 { // minimum sample size for a meaningful rate
			recs = append(recs, venueRec{ref: ref, w: g[0], n: g[1]})
		}
	}
	sort.SliceStable(recs, func(i, j int) bool {
		ri := float64(recs[i].w) / float64(recs[i].n)
		rj := float64(recs[j].w) / float64(recs[j].n)
		if ri != rj {
			return ri > rj
		}
		return recs[i].n > recs[j].n
	})
	out := make([]TeamVenueRecord, 0, 5)
	for i, h := range recs {
		if i >= 5 {
			break
		}
		out = append(out, TeamVenueRecord{
			Team:       displayName(h.ref),
			Key:        h.ref.Base,
			Qualifier:  h.ref.Qual,
			Wins:       h.w,
			Games:      h.n,
			WinRatePct: round1(float64(h.w) / float64(h.n) * 100),
		})
	}
	return out
}

func containsInt(xs []int, x int) bool {
	for _, v := range xs {
		if v == x {
			return true
		}
	}
	return false
}

func isDigitRune(r rune) bool {
	return r >= '0' && r <= '9'
}

// checkSeasonCoverage verifies that the resolved dataset actually contains
// the requested season. When it does not, the error explains the dataset's
// coverage and lists the datasets that do, so an agent can recover (e.g.
// "Serie A 2023" resolves to the 2012-2022 Brasileirão file by default, but
// season 2023 only exists in br_football).
func (s *Store) checkSeasonCoverage(ds string, season int) error {
	var covers []string
	var lo, hi int
	haveRange := false
	for _, d := range s.Datasets {
		if len(d.Seasons) == 0 {
			continue // e.g. the FIFA player dataset
		}
		for _, y := range d.Seasons {
			if y == season {
				covers = append(covers, d.ID)
				break
			}
		}
		if d.ID == ds {
			lo, hi = d.Seasons[0], d.Seasons[0]
			for _, y := range d.Seasons {
				if y < lo {
					lo = y
				}
				if y > hi {
					hi = y
				}
			}
			haveRange = true
		}
	}
	// Covered: nothing to report.
	for _, c := range covers {
		if c == ds {
			return nil
		}
	}
	if !haveRange {
		return nil // no coverage information: assume fine
	}
	msg := fmt.Sprintf("dataset %q has no season %d (it covers %d-%d)", ds, season, lo, hi)
	if len(covers) > 0 {
		msg += fmt.Sprintf("; datasets with season %d: %s", season, strings.Join(covers, ", "))
	} else {
		msg += fmt.Sprintf("; no dataset covers season %d", season)
	}
	return errors.New(msg)
}

// BiggestWins returns the largest victories (by goal difference, then
// total goals, then earliest date) within the filter.
func (s *Store) BiggestWins(competition, dataset string, season int, limit int) []Match {
	type scored struct {
		m      Match
		margin int
		total  int
	}
	var all []scored
	for i := range s.Matches {
		m := &s.Matches[i]
		if dataset != "" && m.Dataset != dataset {
			continue
		}
		if competition != "" && !CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if m.HomeGoals == nil || m.AwayGoals == nil {
			continue
		}
		hg, ag := *m.HomeGoals, *m.AwayGoals
		all = append(all, scored{m: *m, margin: abs(hg - ag), total: hg + ag})
	}
	sort.SliceStable(all, func(i, j int) bool {
		if all[i].margin != all[j].margin {
			return all[i].margin > all[j].margin
		}
		if all[i].total != all[j].total {
			return all[i].total > all[j].total
		}
		return all[i].m.Date < all[j].m.Date
	})
	limit = limitOrDefault(limit, 10, 100)
	out := make([]Match, 0, limit)
	for i, sc := range all {
		if i >= limit {
			break
		}
		out = append(out, sc.m)
	}
	return out
}

func abs(x int) int {
	if x < 0 {
		return -x
	}
	return x
}

// ListTeams enumerates the clubs appearing in the filtered match set.
func (s *Store) ListTeams(competition, dataset string, season int) []TeamInfo {
	type tacc struct {
		display  string
		variants map[string]bool
		matches  int
	}
	byKey := map[TeamRef]*tacc{}
	var order []TeamRef

	add := func(ref TeamRef, raw string) {
		a, ok := byKey[ref]
		if !ok {
			a = &tacc{display: s.DisplayName(ref), variants: map[string]bool{}}
			byKey[ref] = a
			order = append(order, ref)
		}
		raw = strings.TrimSpace(raw)
		if raw != "" {
			a.variants[raw] = true
		}
	}

	for i := range s.Matches {
		m := &s.Matches[i]
		if dataset != "" && m.Dataset != dataset {
			continue
		}
		if competition != "" && !CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		add(m.Home, m.HomeTeam)
		add(m.Away, m.AwayTeam)
		byKey[m.Home].matches++
		byKey[m.Away].matches++
	}

	out := make([]TeamInfo, 0, len(order))
	for _, ref := range order {
		a := byKey[ref]
		variants := make([]string, 0, len(a.variants))
		for v := range a.variants {
			variants = append(variants, v)
		}
		sort.Strings(variants)
		out = append(out, TeamInfo{
			Key: ref.Base, Qualifier: ref.Qual, DisplayName: a.display,
			Variants: variants, Matches: a.matches, // club appearances (home or away)
		})
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Matches != out[j].Matches {
			return out[i].Matches > out[j].Matches
		}
		return out[i].Key < out[j].Key
	})
	return out
}

// SeasonSummary aggregates one season of one competition from one
// dataset, including the calculated champion.
func (s *Store) SeasonSummary(competition string, season int, dataset string) (SeasonSummary, error) {
	sum := SeasonSummary{Season: season, Competition: competition}
	if season <= 0 {
		return sum, errors.New("season is required")
	}
	rows, ds, err := s.Standings(competition, season, dataset)
	if err != nil {
		return sum, err
	}
	sum.Dataset = ds
	stats, err := s.AggregateStats(competition, ds, season)
	if err != nil {
		return sum, err
	}
	sum.Matches = stats.TotalMatches
	sum.WithScore = stats.WithScore
	sum.AverageGoals = stats.AverageGoalsPerMatch
	sum.HomeWinRatePct = stats.HomeWinRatePct
	sum.AwayWinRatePct = stats.AwayWinRatePct
	if len(rows) > 0 {
		champ := rows[0]
		sum.Champion = &champ
	}
	if len(rows) > 5 {
		rows = rows[:5]
	}
	sum.Top = rows
	return sum, nil
}
