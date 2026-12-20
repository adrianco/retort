package main

import (
	"sort"
	"strings"
	"time"
)

// MatchQuery filters matches; empty/zero fields are ignored.
type MatchQuery struct {
	Team        string // either side
	HomeTeam    string
	AwayTeam    string
	Opponent    string // with Team: head-to-head
	Competition string
	Season      int
	From        string // YYYY-MM-DD or other ParseDate format
	To          string
	Limit       int
}

func (s *Store) SearchMatches(q MatchQuery) []Match {
	limit := q.Limit
	if limit <= 0 {
		limit = 20
	}
	var from, to time.Time
	if q.From != "" {
		if t, err := ParseDate(q.From); err == nil {
			from = t
		}
	}
	if q.To != "" {
		if t, err := ParseDate(q.To); err == nil {
			to = t
		}
	}
	var out []Match
	for _, m := range s.Matches {
		if q.Team != "" && !TeamMatches(q.Team, m.HomeTeam) && !TeamMatches(q.Team, m.AwayTeam) {
			continue
		}
		if q.HomeTeam != "" && !TeamMatches(q.HomeTeam, m.HomeTeam) {
			continue
		}
		if q.AwayTeam != "" && !TeamMatches(q.AwayTeam, m.AwayTeam) {
			continue
		}
		if q.Opponent != "" && q.Team != "" {
			if !((TeamMatches(q.Team, m.HomeTeam) && TeamMatches(q.Opponent, m.AwayTeam)) ||
				(TeamMatches(q.Team, m.AwayTeam) && TeamMatches(q.Opponent, m.HomeTeam))) {
				continue
			}
		}
		if q.Season != 0 && m.Season != q.Season {
			continue
		}
		if !CompetitionMatches(q.Competition, m.Competition) {
			continue
		}
		if !from.IsZero() && m.HasDate && m.Date.Before(from) {
			continue
		}
		if !to.IsZero() && m.HasDate {
			// To is inclusive of the whole day when no time given.
			end := to.Add(24*time.Hour - time.Nanosecond)
			if m.Date.After(end) {
				continue
			}
		}
		out = append(out, m)
		if len(out) >= limit {
			break
		}
	}
	return out
}

type HeadToHead struct {
	TeamA, TeamB                 string
	WinsA, WinsB, Draws, Matches int
	MatchesList                  []Match
}

func (s *Store) HeadToHead(a, b string) HeadToHead {
	h := HeadToHead{TeamA: a, TeamB: b}
	h.MatchesList = s.SearchMatches(MatchQuery{Team: a, Opponent: b, Limit: 10000})
	for _, m := range h.MatchesList {
		h.Matches++
		switch {
		case m.IsDraw():
			h.Draws++
		case TeamMatches(a, m.HomeTeam) && m.HomeGoals > m.AwayGoals:
			h.WinsA++
		case TeamMatches(a, m.AwayTeam) && m.AwayGoals > m.HomeGoals:
			h.WinsA++
		default:
			h.WinsB++
		}
	}
	return h
}

type TeamStatsResult struct {
	Team                                                 string
	Season                                               int
	Competition                                          string
	HomeOnly, AwayOnly                                   bool
	Matches, Wins, Draws, Losses, GoalsFor, GoalsAgainst int
	WinRate                                              float64
}

func (s *Store) TeamStats(team string, season int, competition string, homeOnly, awayOnly bool) TeamStatsResult {
	r := TeamStatsResult{Team: team, Season: season, Competition: competition, HomeOnly: homeOnly, AwayOnly: awayOnly}
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if !CompetitionMatches(competition, m.Competition) {
			continue
		}
		isHome := TeamMatches(team, m.HomeTeam)
		isAway := TeamMatches(team, m.AwayTeam)
		if homeOnly && !isHome || awayOnly && !isAway || (!isHome && !isAway) {
			continue
		}
		r.Matches++
		var gf, ga int
		if isHome {
			gf, ga = m.HomeGoals, m.AwayGoals
		} else {
			gf, ga = m.AwayGoals, m.HomeGoals
		}
		r.GoalsFor += gf
		r.GoalsAgainst += ga
		switch {
		case gf > ga:
			r.Wins++
		case gf < ga:
			r.Losses++
		default:
			r.Draws++
		}
	}
	if r.Matches > 0 {
		r.WinRate = 100 * float64(r.Wins) / float64(r.Matches)
	}
	return r
}

type Standing struct {
	Team                                                                        string
	Played, Wins, Draws, Losses, GoalsFor, GoalsAgainst, GoalDifference, Points int
	Competition                                                                 string
	Season                                                                      int
}

func (s *Store) Standings(competition string, season int) []Standing {
	byKey := map[string]*Standing{}
	for _, m := range s.Matches {
		if !CompetitionMatches(competition, m.Competition) || (season != 0 && m.Season != season) {
			continue
		}
		apply := func(key, display string, gf, ga int) {
			st, ok := byKey[key]
			if !ok {
				st = &Standing{Team: display, Competition: m.Competition, Season: m.Season}
				byKey[key] = st
			}
			st.Played++
			st.GoalsFor += gf
			st.GoalsAgainst += ga
			switch {
			case gf > ga:
				st.Wins++
				st.Points += 3
			case gf < ga:
				st.Losses++
			default:
				st.Draws++
				st.Points++
			}
		}
		apply(m.HomeKey, m.HomeTeam, m.HomeGoals, m.AwayGoals)
		apply(m.AwayKey, m.AwayTeam, m.AwayGoals, m.HomeGoals)
	}
	out := make([]Standing, 0, len(byKey))
	for _, st := range byKey {
		st.GoalDifference = st.GoalsFor - st.GoalsAgainst
		out = append(out, *st)
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Points != out[j].Points {
			return out[i].Points > out[j].Points
		}
		if out[i].Wins != out[j].Wins {
			return out[i].Wins > out[j].Wins
		}
		if out[i].GoalDifference != out[j].GoalDifference {
			return out[i].GoalDifference > out[j].GoalDifference
		}
		if out[i].GoalsFor != out[j].GoalsFor {
			return out[i].GoalsFor > out[j].GoalsFor
		}
		return out[i].Team < out[j].Team
	})
	return out
}

type ScoringTeam struct {
	Team          string
	GoalsFor      int
	Played        int
	GoalsPerMatch float64
}

func (s *Store) TopScoringTeams(competition string, season, limit int) []ScoringTeam {
	byKey := map[string]*ScoringTeam{}
	for _, m := range s.Matches {
		if !CompetitionMatches(competition, m.Competition) || (season != 0 && m.Season != season) {
			continue
		}
		apply := func(key, display string, gf int) {
			st, ok := byKey[key]
			if !ok {
				st = &ScoringTeam{Team: display}
				byKey[key] = st
			}
			st.Played++
			st.GoalsFor += gf
		}
		apply(m.HomeKey, m.HomeTeam, m.HomeGoals)
		apply(m.AwayKey, m.AwayTeam, m.AwayGoals)
	}
	out := make([]ScoringTeam, 0, len(byKey))
	for _, st := range byKey {
		if st.Played > 0 {
			st.GoalsPerMatch = float64(st.GoalsFor) / float64(st.Played)
		}
		out = append(out, *st)
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].GoalsFor != out[j].GoalsFor {
			return out[i].GoalsFor > out[j].GoalsFor
		}
		return out[i].Team < out[j].Team
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

func (s *Store) BiggestWins(competition string, limit int) []Match {
	var out []Match
	for _, m := range s.Matches {
		if CompetitionMatches(competition, m.Competition) && m.Margin() > 0 {
			out = append(out, m)
		}
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Margin() != out[j].Margin() {
			return out[i].Margin() > out[j].Margin()
		}
		if out[i].TotalGoals() != out[j].TotalGoals() {
			return out[i].TotalGoals() > out[j].TotalGoals()
		}
		return out[i].Date.Before(out[j].Date)
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

type CompetitionStatsResult struct {
	Competition                        string
	Season                             int
	Matches                            int
	Goals                              int
	AvgGoals                           float64
	HomeWins                           int
	AwayWins                           int
	Draws                              int
	HomeWinRate, AwayWinRate, DrawRate float64
}

func (s *Store) CompetitionStats(competition string, season int) CompetitionStatsResult {
	r := CompetitionStatsResult{Competition: competition, Season: season}
	for _, m := range s.Matches {
		if !CompetitionMatches(competition, m.Competition) || (season != 0 && m.Season != season) {
			continue
		}
		r.Matches++
		r.Goals += m.TotalGoals()
		switch {
		case m.HomeGoals > m.AwayGoals:
			r.HomeWins++
		case m.AwayGoals > m.HomeGoals:
			r.AwayWins++
		default:
			r.Draws++
		}
	}
	if r.Matches > 0 {
		r.AvgGoals = float64(r.Goals) / float64(r.Matches)
		r.HomeWinRate = 100 * float64(r.HomeWins) / float64(r.Matches)
		r.AwayWinRate = 100 * float64(r.AwayWins) / float64(r.Matches)
		r.DrawRate = 100 * float64(r.Draws) / float64(r.Matches)
	}
	return r
}

// BestRecord ranks teams by win rate in the requested venue. Teams with fewer
// than minMatches are excluded so a 1-0 fluke does not top the list.
func (s *Store) BestRecord(competition string, season int, away bool, limit, minMatches int) []TeamStatsResult {
	if minMatches <= 0 {
		minMatches = 5
	}
	seen := map[string]string{} // key -> display
	for _, m := range s.Matches {
		if !CompetitionMatches(competition, m.Competition) || (season != 0 && m.Season != season) {
			continue
		}
		seen[m.HomeKey] = m.HomeTeam
		seen[m.AwayKey] = m.AwayTeam
	}
	var out []TeamStatsResult
	for _, display := range seen {
		r := s.TeamStats(display, season, competition, !away, away)
		if r.Matches >= minMatches {
			out = append(out, r)
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].WinRate != out[j].WinRate {
			return out[i].WinRate > out[j].WinRate
		}
		return out[i].Wins > out[j].Wins
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

var rivalPairs = [][2]string{
	{"Flamengo", "Fluminense"}, {"Corinthians", "Palmeiras"}, {"Corinthians", "Santos"},
	{"Palmeiras", "Santos"}, {"São Paulo", "Corinthians"}, {"São Paulo", "Palmeiras"},
	{"Atlético Mineiro", "Cruzeiro"}, {"Grêmio", "Internacional"}, {"Fluminense", "Vasco"},
	{"Botafogo", "Flamengo"}, {"Athletico Paranaense", "Coritiba"}, {"Ceará", "Fortaleza"},
}

func (s *Store) Derbies(season int, competition string) []Match {
	var out []Match
	for _, m := range s.Matches {
		if season != 0 && m.Season != season || !CompetitionMatches(competition, m.Competition) {
			continue
		}
		for _, p := range rivalPairs {
			if (TeamMatches(p[0], m.HomeTeam) && TeamMatches(p[1], m.AwayTeam)) ||
				(TeamMatches(p[1], m.HomeTeam) && TeamMatches(p[0], m.AwayTeam)) {
				out = append(out, m)
				break
			}
		}
	}
	return out
}

func (s *Store) CompetitionsFor(team string) []string {
	seen := map[string]bool{}
	var out []string
	for _, m := range s.Matches {
		if TeamMatches(team, m.HomeTeam) || TeamMatches(team, m.AwayTeam) {
			if !seen[m.Competition] {
				seen[m.Competition] = true
				out = append(out, m.Competition)
			}
		}
	}
	sort.Strings(out)
	return out
}

// PlayerQuery filters players; empty fields ignored.
type PlayerQuery struct {
	Name, Nationality, Club, Position string
	MinOverall, Limit                 int
}

func positionGroupIncludes(pos, group string) bool {
	switch strings.ToLower(group) {
	case "forward", "forwards", "fwd":
		return strings.Contains(" ST CF LW LF RW RF LS RS ", " "+strings.ToUpper(pos)+" ")
	case "midfielder", "midfielders", "midfield":
		return strings.Contains(" CM CAM CDM LAM RAM LM RM LCM RCM LDM RDM ", " "+strings.ToUpper(pos)+" ")
	case "defender", "defenders", "defense", "defence":
		return strings.Contains(" CB LB RB LCB RCB LWB RWB ", " "+strings.ToUpper(pos)+" ")
	case "goalkeeper", "goalkeepers", "gk":
		return strings.ToUpper(pos) == "GK"
	}
	return strings.ToUpper(pos) == strings.ToUpper(group)
}

func (s *Store) SearchPlayers(q PlayerQuery) []Player {
	limit := q.Limit
	if limit <= 0 {
		limit = 20
	}
	var out []Player
	for _, p := range s.Players {
		if q.Name != "" && !strings.Contains(NormalizeString(p.Name), NormalizeString(q.Name)) {
			continue
		}
		if q.Nationality != "" && NormalizeString(p.Nationality) != NormalizeString(q.Nationality) {
			continue
		}
		if q.Club != "" && !strings.Contains(NormalizeString(p.Club), NormalizeString(q.Club)) {
			continue
		}
		if q.Position != "" && !positionGroupIncludes(p.Position, q.Position) {
			continue
		}
		if q.MinOverall > 0 && p.Overall < q.MinOverall {
			continue
		}
		out = append(out, p)
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Overall != out[j].Overall {
			return out[i].Overall > out[j].Overall
		}
		if out[i].Potential != out[j].Potential {
			return out[i].Potential > out[j].Potential
		}
		return out[i].Name < out[j].Name
	})
	if len(out) > limit {
		out = out[:limit]
	}
	return out
}

// BrazilianClubs tallies Brazilian players by (normalized) club.
func (s *Store) BrazilianPlayersByClub(limit int) []map[string]any {
	byClub := map[string][]Player{}
	for _, p := range s.Players {
		if NormalizeString(p.Nationality) == "brazil" && p.Club != "" {
			byClub[p.Club] = append(byClub[p.Club], p)
		}
	}
	var out []map[string]any
	for club, ps := range byClub {
		sum := 0
		for _, p := range ps {
			sum += p.Overall
		}
		out = append(out, map[string]any{"club": club, "count": len(ps), "avg_overall": float64(sum) / float64(len(ps))})
	}
	sort.Slice(out, func(i, j int) bool { return out[i]["count"].(int) > out[j]["count"].(int) })
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}
