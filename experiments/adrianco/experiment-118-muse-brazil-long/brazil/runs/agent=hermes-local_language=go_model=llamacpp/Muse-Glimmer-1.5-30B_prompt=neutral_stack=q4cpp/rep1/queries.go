package main

import (
	"sort"
	"strings"
	"time"
)

type MatchFilter struct {
	Team        string
	Opponent    string
	Competition string
	Season      int
	DateFrom    string // YYYY-MM-DD
	DateTo      string
	Limit       int
	Offset      int
}

func (s *Store) filterMatches(f MatchFilter) []Match {
	var from, to time.Time
	if f.DateFrom != "" {
		if t, ok := parseDate(f.DateFrom); ok {
			from = t
		}
	}
	if f.DateTo != "" {
		if t, ok := parseDate(f.DateTo); ok {
			// inclusive through end of that day
			to = t.Add(24*time.Hour - time.Nanosecond)
		}
	}
	teamKey, oppKey := NormalizeTeam(f.Team), NormalizeTeam(f.Opponent)
	var out []Match
	for _, m := range s.Matches {
		if teamKey != "" && m.HomeKey() != teamKey && m.AwayKey() != teamKey {
			continue
		}
		if oppKey != "" && m.HomeKey() != oppKey && m.AwayKey() != oppKey {
			continue
		}
		if teamKey != "" && oppKey != "" {
			if !((m.HomeKey() == teamKey && m.AwayKey() == oppKey) || (m.HomeKey() == oppKey && m.AwayKey() == teamKey)) {
				continue
			}
		}
		if f.Season != 0 && m.Season != f.Season {
			continue
		}
		if !CompetitionMatches(m.Competition, f.Competition) {
			continue
		}
		if !from.IsZero() && m.Date.Before(from) {
			continue
		}
		if !to.IsZero() && m.Date.After(to) {
			continue
		}
		out = append(out, m)
	}
	sort.SliceStable(out, func(i, j int) bool { return out[i].Date.Before(out[j].Date) })
	if f.Offset < 0 {
		f.Offset = 0
	}
	if f.Offset < len(out) {
		out = out[f.Offset:]
	} else {
		out = nil
	}
	if f.Limit > 0 && len(out) > f.Limit {
		out = out[:f.Limit]
	}
	return out
}

func (s *Store) SearchMatches(f MatchFilter) []Match { return s.filterMatches(f) }

type TeamStats struct {
	Team         string     `json:"team"`
	Season       int        `json:"season,omitempty"`
	Competition  string     `json:"competition,omitempty"`
	Matches      int        `json:"matches"`
	Wins         int        `json:"wins"`
	Draws        int        `json:"draws"`
	Losses       int        `json:"losses"`
	GoalsFor     int        `json:"goals_for"`
	GoalsAgainst int        `json:"goals_against"`
	Points       int        `json:"points"`
	WinRate      float64    `json:"win_rate"`
	Home         *TeamStats `json:"home,omitempty"`
	Away         *TeamStats `json:"away,omitempty"`
}

// TeamStats computes W/D/L and goals for a team, with home/away splits.
func (s *Store) TeamStats(team string, season int, competition string, homeOnly, awayOnly bool) TeamStats {
	key := NormalizeTeam(team)
	var st TeamStats
	st.Team = key
	if season != 0 {
		st.Season = season
	}
	if competition != "" {
		st.Competition = competition
	}
	home := &TeamStats{Team: key}
	away := &TeamStats{Team: key}
	add := func(ts *TeamStats, gf, ga int) {
		ts.Matches++
		ts.GoalsFor += gf
		ts.GoalsAgainst += ga
		switch {
		case gf > ga:
			ts.Wins++
			ts.Points += 3
		case gf == ga:
			ts.Draws++
			ts.Points++
		default:
			ts.Losses++
		}
	}
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if !CompetitionMatches(m.Competition, competition) {
			continue
		}
		if m.HomeKey() == key {
			if !awayOnly {
				add(&st, m.HomeGoals, m.AwayGoals)
				add(home, m.HomeGoals, m.AwayGoals)
			}
		} else if m.AwayKey() == key {
			if !homeOnly {
				add(&st, m.AwayGoals, m.HomeGoals)
				add(away, m.AwayGoals, m.HomeGoals)
			}
		}
	}
	winRate := func(ts *TeamStats) float64 {
		if ts.Matches == 0 {
			return 0
		}
		return float64(ts.Wins) / float64(ts.Matches)
	}
	st.WinRate = winRate(&st)
	home.WinRate, away.WinRate = winRate(home), winRate(away)
	st.Home, st.Away = home, away
	return st
}

type HeadToHead struct {
	Team1     string  `json:"team1"`
	Team2     string  `json:"team2"`
	Team1Wins int     `json:"team1_wins"`
	Team2Wins int     `json:"team2_wins"`
	Draws     int     `json:"draws"`
	Matches   []Match `json:"matches"`
	Total     int     `json:"total"`
}

func (s *Store) HeadToHead(team1, team2, competition string, season, limit int) HeadToHead {
	h := HeadToHead{Team1: NormalizeTeam(team1), Team2: NormalizeTeam(team2)}
	ms := s.filterMatches(MatchFilter{Team: team1, Opponent: team2, Competition: competition, Season: season})
	h.Total = len(ms)
	for _, m := range ms {
		switch {
		case m.HomeGoals > m.AwayGoals && m.HomeKey() == h.Team1:
			h.Team1Wins++
		case m.AwayGoals > m.HomeGoals && m.AwayKey() == h.Team1:
			h.Team1Wins++
		case m.HomeGoals > m.AwayGoals && m.HomeKey() == h.Team2:
			h.Team2Wins++
		case m.AwayGoals > m.HomeGoals && m.AwayKey() == h.Team2:
			h.Team2Wins++
		default:
			h.Draws++
		}
	}
	if limit > 0 && len(ms) > limit {
		ms = ms[len(ms)-limit:] // most recent
	}
	h.Matches = ms
	return h
}

type StandingRow struct {
	Rank         int     `json:"rank"`
	Team         string  `json:"team"`
	Played       int     `json:"played"`
	Wins         int     `json:"wins"`
	Draws        int     `json:"draws"`
	Losses       int     `json:"losses"`
	GoalsFor     int     `json:"goals_for"`
	GoalsAgainst int     `json:"goals_against"`
	GoalDiff     int     `json:"goal_difference"`
	Points       int     `json:"points"`
	WinRate      float64 `json:"win_rate"`
}

func (s *Store) Standings(competition string, season int) []StandingRow {
	agg := map[string]*StandingRow{}
	display := map[string]string{}
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if !CompetitionMatches(m.Competition, competition) {
			continue
		}
		for _, side := range []struct {
			key, raw string
			gf, ga   int
		}{
			{m.HomeKey(), m.HomeTeam, m.HomeGoals, m.AwayGoals},
			{m.AwayKey(), m.AwayTeam, m.AwayGoals, m.HomeGoals},
		} {
			r, ok := agg[side.key]
			if !ok {
				r = &StandingRow{Team: side.key}
				agg[side.key] = r
				if _, seen := display[side.key]; !seen {
					display[side.key] = cleanDisplayName(side.raw)
				}
			}
			r.Played++
			r.GoalsFor += side.gf
			r.GoalsAgainst += side.ga
			switch {
			case side.gf > side.ga:
				r.Wins++
				r.Points += 3
			case side.gf == side.ga:
				r.Draws++
				r.Points++
			default:
				r.Losses++
			}
		}
	}
	rows := make([]StandingRow, 0, len(agg))
	for k, r := range agg {
		r.Team = display[k]
		r.GoalDiff = r.GoalsFor - r.GoalsAgainst
		if r.Played > 0 {
			r.WinRate = float64(r.Wins) / float64(r.Played)
		}
		rows = append(rows, *r)
	}
	sort.Slice(rows, func(i, j int) bool {
		if rows[i].Points != rows[j].Points {
			return rows[i].Points > rows[j].Points
		}
		if rows[i].GoalDiff != rows[j].GoalDiff {
			return rows[i].GoalDiff > rows[j].GoalDiff
		}
		if rows[i].GoalsFor != rows[j].GoalsFor {
			return rows[i].GoalsFor > rows[j].GoalsFor
		}
		return rows[i].Team < rows[j].Team
	})
	for i := range rows {
		rows[i].Rank = i + 1
	}
	return rows
}

func cleanDisplayName(s string) string {
	// Strip state suffix for display: "Palmeiras-SP" -> "Palmeiras".
	if i := strings.LastIndex(s, "-"); i >= 0 && len(s)-i-1 == 2 {
		return strings.TrimSpace(s[:i])
	}
	return s
}

type DatasetStats struct {
	Competition     string  `json:"competition,omitempty"`
	Season          int     `json:"season,omitempty"`
	Matches         int     `json:"matches"`
	Goals           int     `json:"goals"`
	AvgGoals        float64 `json:"avg_goals_per_match"`
	HomeWins        int     `json:"home_wins"`
	Draws           int     `json:"draws"`
	AwayWins        int     `json:"away_wins"`
	HomeWinRate     float64 `json:"home_win_rate"`
	DrawRate        float64 `json:"draw_rate"`
	AwayWinRate     float64 `json:"away_win_rate"`
	TopScoringTeam  string  `json:"top_scoring_team,omitempty"`
	TopScoringGoals int     `json:"top_scoring_goals,omitempty"`
}

func (s *Store) DatasetStats(competition string, season int) DatasetStats {
	var d DatasetStats
	d.Competition, d.Season = competition, season
	goalsByTeam := map[string]int{}
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if !CompetitionMatches(m.Competition, competition) {
			continue
		}
		d.Matches++
		d.Goals += m.HomeGoals + m.AwayGoals
		goalsByTeam[m.HomeKey()] += m.HomeGoals
		goalsByTeam[m.AwayKey()] += m.AwayGoals
		switch {
		case m.HomeGoals > m.AwayGoals:
			d.HomeWins++
		case m.HomeGoals < m.AwayGoals:
			d.AwayWins++
		default:
			d.Draws++
		}
	}
	if d.Matches > 0 {
		d.AvgGoals = float64(d.Goals) / float64(d.Matches)
		d.HomeWinRate = float64(d.HomeWins) / float64(d.Matches)
		d.DrawRate = float64(d.Draws) / float64(d.Matches)
		d.AwayWinRate = float64(d.AwayWins) / float64(d.Matches)
	}
	for k, v := range goalsByTeam {
		if v > d.TopScoringGoals {
			d.TopScoringGoals, d.TopScoringTeam = v, k
		}
	}
	return d
}

func (s *Store) BiggestWins(competition string, season, limit int) []Match {
	var ms []Match
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if !CompetitionMatches(m.Competition, competition) {
			continue
		}
		ms = append(ms, m)
	}
	sort.SliceStable(ms, func(i, j int) bool {
		if ms[i].Margin() != ms[j].Margin() {
			return ms[i].Margin() > ms[j].Margin()
		}
		if ms[i].HomeGoals+ms[i].AwayGoals != ms[j].HomeGoals+ms[j].AwayGoals {
			return ms[i].HomeGoals+ms[i].AwayGoals > ms[j].HomeGoals+ms[j].AwayGoals
		}
		return ms[i].Date.Before(ms[j].Date)
	})
	if limit > 0 && len(ms) > limit {
		ms = ms[:limit]
	}
	return ms
}

func (s *Store) TeamCompetitions(team string) map[string]int {
	key := NormalizeTeam(team)
	out := map[string]int{}
	for _, m := range s.Matches {
		if m.HomeKey() == key || m.AwayKey() == key {
			out[m.Competition]++
		}
	}
	return out
}

type PlayerFilter struct {
	Name, Nationality, Club, Position string
	MinOverall, Limit, Offset         int
	Sort                              string // "overall" (default), "potential", "name"
	BrazilianOnly                     bool
}

func (s *Store) SearchPlayers(f PlayerFilter) []Player {
	var out []Player
	for _, p := range s.Players {
		if f.Name != "" && !strings.Contains(NormalizeText(p.Name), NormalizeText(f.Name)) {
			continue
		}
		if f.Nationality != "" && !strings.EqualFold(p.Nationality, f.Nationality) {
			continue
		}
		if f.BrazilianOnly && !strings.EqualFold(p.Nationality, "Brazil") {
			continue
		}
		if f.Club != "" && !strings.Contains(NormalizeText(p.Club), NormalizeText(f.Club)) {
			continue
		}
		if f.Position != "" && !strings.EqualFold(strings.TrimSpace(p.Position), strings.TrimSpace(f.Position)) {
			continue
		}
		if f.MinOverall > 0 && p.Overall < f.MinOverall {
			continue
		}
		out = append(out, p)
	}
	switch f.Sort {
	case "potential":
		sort.SliceStable(out, func(i, j int) bool { return out[i].Potential > out[j].Potential })
	case "name":
		sort.SliceStable(out, func(i, j int) bool { return out[i].Name < out[j].Name })
	default:
		sort.SliceStable(out, func(i, j int) bool {
			if out[i].Overall != out[j].Overall {
				return out[i].Overall > out[j].Overall
			}
			return out[i].Name < out[j].Name
		})
	}
	if f.Offset < 0 {
		f.Offset = 0
	}
	if f.Offset < len(out) {
		out = out[f.Offset:]
	} else {
		out = nil
	}
	if f.Limit > 0 && len(out) > f.Limit {
		out = out[:f.Limit]
	}
	return out
}

func (s *Store) BestHomeRecord(minMatches int, competition string, season int) (TeamStats, bool) {
	best := TeamStats{}
	found := false
	seen := map[string]bool{}
	for _, m := range s.Matches {
		for _, k := range []string{m.HomeKey(), m.AwayKey()} {
			if seen[k] {
				continue
			}
			seen[k] = true
			st := s.TeamStats(k, season, competition, true, false)
			if st.Matches < minMatches {
				continue
			}
			if !found || st.WinRate > best.WinRate || (st.WinRate == best.WinRate && st.Wins > best.Wins) {
				best, found = st, true
			}
		}
	}
	return best, found
}
