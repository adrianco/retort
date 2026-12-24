package main

import (
	"sort"
	"strings"
)

// TeamStats aggregates a team's results, optionally scoped.
func (s *Store) TeamStats(team, competition string, season int, homeOnly, awayOnly bool) TeamRecord {
	r := TeamRecord{Team: NormalizeTeam(team).Name}
	key := NormalizeTeam(team).Key
	comp := NormalizeCompetition(competition)
	for _, m := range s.Matches {
		if season != 0 && m.Season != season {
			continue
		}
		if competition != "" && m.Competition != comp {
			continue
		}
		isHome := teamMatches(key, m.HomeKey)
		isAway := teamMatches(key, m.AwayKey)
		if !isHome && !isAway {
			continue
		}
		if homeOnly && !isHome || awayOnly && !isAway {
			continue
		}
		r.Matches++
		if isHome {
			r.HomeGoalsFor += m.HomeGoal
			r.HomeGoalsAgainst += m.AwayGoal
			switch {
			case m.HomeGoal > m.AwayGoal:
				r.HomeWins++
			case m.HomeGoal < m.AwayGoal:
				r.HomeLosses++
			default:
				r.HomeDraws++
			}
		} else {
			r.AwayGoalsFor += m.AwayGoal
			r.AwayGoalsAgainst += m.HomeGoal
			switch {
			case m.AwayGoal > m.HomeGoal:
				r.AwayWins++
			case m.AwayGoal < m.HomeGoal:
				r.AwayLosses++
			default:
				r.AwayDraws++
			}
		}
	}
	r.Wins = r.HomeWins + r.AwayWins
	r.Draws = r.HomeDraws + r.AwayDraws
	r.Losses = r.HomeLosses + r.AwayLosses
	r.GoalsFor = r.HomeGoalsFor + r.AwayGoalsFor
	r.GoalsAgainst = r.HomeGoalsAgainst + r.AwayGoalsAgainst
	return r
}

type HeadToHead struct {
	TeamA   string  `json:"team_a"`
	TeamB   string  `json:"team_b"`
	WinsA   int     `json:"wins_a"`
	WinsB   int     `json:"wins_b"`
	Draws   int     `json:"draws"`
	Matches int     `json:"matches"`
	GoalsA  int     `json:"goals_a"`
	GoalsB  int     `json:"goals_b"`
	Results []Match `json:"results"`
}

// HeadToHead returns every meeting of A and B (deduped across sources).
func (s *Store) HeadToHead(a, b, competition string, season int) HeadToHead {
	res := s.SearchMatches(MatchQuery{Team: a, Opponent: b, Competition: competition, Season: season})
	h := HeadToHead{TeamA: NormalizeTeam(a).Name, TeamB: NormalizeTeam(b).Name}
	h.Results = res
	ak, bk := NormalizeTeam(a).Key, NormalizeTeam(b).Key
	for _, m := range res {
		h.Matches++
		if teamMatches(ak, m.HomeKey) {
			h.GoalsA += m.HomeGoal
			h.GoalsB += m.AwayGoal
			if m.HomeGoal > m.AwayGoal {
				h.WinsA++
			} else if m.HomeGoal < m.AwayGoal {
				h.WinsB++
			} else {
				h.Draws++
			}
		} else if teamMatches(bk, m.HomeKey) {
			h.GoalsB += m.HomeGoal
			h.GoalsA += m.AwayGoal
			if m.HomeGoal > m.AwayGoal {
				h.WinsB++
			} else if m.HomeGoal < m.AwayGoal {
				h.WinsA++
			} else {
				h.Draws++
			}
		}
	}
	return h
}

type StandingRow struct {
	Position     int    `json:"position"`
	Team         string `json:"team"`
	Played       int    `json:"played"`
	Wins         int    `json:"wins"`
	Draws        int    `json:"draws"`
	Losses       int    `json:"losses"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
	GoalDiff     int    `json:"goal_difference"`
	Points       int    `json:"points"`
}

// Standings computes a league table from scored matches in one competition/season.
func (s *Store) Standings(competition string, season int) []StandingRow {
	comp := NormalizeCompetition(competition)
	byKey := map[string]*StandingRow{}
	for _, m := range s.Matches {
		if competition != "" && m.Competition != comp {
			continue
		}
		if season != 0 && m.Season != season {
			continue
		}
		home, away := byKey[m.HomeKey], byKey[m.AwayKey]
		if home == nil {
			home = &StandingRow{Team: m.Home}
			byKey[m.HomeKey] = home
		}
		if away == nil {
			away = &StandingRow{Team: m.Away}
			byKey[m.AwayKey] = away
		}
		home.Played++
		away.Played++
		home.GoalsFor += m.HomeGoal
		home.GoalsAgainst += m.AwayGoal
		away.GoalsFor += m.AwayGoal
		away.GoalsAgainst += m.HomeGoal
		switch {
		case m.HomeGoal > m.AwayGoal:
			home.Wins++
			away.Losses++
			home.Points += 3
		case m.HomeGoal < m.AwayGoal:
			away.Wins++
			home.Losses++
			away.Points += 3
		default:
			home.Draws++
			away.Draws++
			home.Points++
			away.Points++
		}
	}
	rows := make([]StandingRow, 0, len(byKey))
	for _, r := range byKey {
		r.GoalDiff = r.GoalsFor - r.GoalsAgainst
		rows = append(rows, *r)
	}
	sort.SliceStable(rows, func(i, j int) bool {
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
		rows[i].Position = i + 1
	}
	return rows
}

type CompetitionStats struct {
	Competition  string  `json:"competition"`
	Season       int     `json:"season,omitempty"`
	Matches      int     `json:"matches"`
	Goals        int     `json:"total_goals"`
	AverageGoals float64 `json:"average_goals_per_match"`
	HomeWins     int     `json:"home_wins"`
	Draws        int     `json:"draws"`
	AwayWins     int     `json:"away_wins"`
	HomeWinRate  float64 `json:"home_win_rate"`
	DrawRate     float64 `json:"draw_rate"`
	AwayWinRate  float64 `json:"away_win_rate"`
}

func (s *Store) CompetitionStats(competition string, season int) CompetitionStats {
	comp := NormalizeCompetition(competition)
	st := CompetitionStats{Competition: comp, Season: season}
	for _, m := range s.Matches {
		if competition != "" && m.Competition != comp {
			continue
		}
		if season != 0 && m.Season != season {
			continue
		}
		st.Matches++
		st.Goals += m.HomeGoal + m.AwayGoal
		switch {
		case m.HomeGoal > m.AwayGoal:
			st.HomeWins++
		case m.HomeGoal < m.AwayGoal:
			st.AwayWins++
		default:
			st.Draws++
		}
	}
	if st.Matches > 0 {
		st.AverageGoals = float64(st.Goals) / float64(st.Matches)
		st.HomeWinRate = float64(st.HomeWins) / float64(st.Matches)
		st.DrawRate = float64(st.Draws) / float64(st.Matches)
		st.AwayWinRate = float64(st.AwayWins) / float64(st.Matches)
	}
	return st
}

// BiggestWins returns matches sorted by goal margin, then total goals.
func (s *Store) BiggestWins(competition string, season, limit int) []Match {
	comp := NormalizeCompetition(competition)
	var out []Match
	for _, m := range s.Matches {
		if competition != "" && m.Competition != comp {
			continue
		}
		if season != 0 && m.Season != season {
			continue
		}
		out = append(out, m)
	}
	sort.SliceStable(out, func(i, j int) bool {
		mi := absInt(out[i].HomeGoal - out[i].AwayGoal)
		mj := absInt(out[j].HomeGoal - out[j].AwayGoal)
		if mi != mj {
			return mi > mj
		}
		return out[i].HomeGoal+out[i].AwayGoal > out[j].HomeGoal+out[j].AwayGoal
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

func absInt(n int) int {
	if n < 0 {
		return -n
	}
	return n
}

// BestRecords ranks teams by home or away win rate (min 5 matches).
func (s *Store) BestRecords(home bool, competition string, season, limit int) []TeamRecord {
	byKey := map[string]*TeamRecord{}
	for _, m := range s.Matches {
		if competition != "" && m.Competition != NormalizeCompetition(competition) {
			continue
		}
		if season != 0 && m.Season != season {
			continue
		}
		var key, name string
		var gf, ga int
		if home {
			key, name, gf, ga = m.HomeKey, m.Home, m.HomeGoal, m.AwayGoal
		} else {
			key, name, gf, ga = m.AwayKey, m.Away, m.AwayGoal, m.HomeGoal
		}
		r := byKey[key]
		if r == nil {
			r = &TeamRecord{Team: name}
			byKey[key] = r
		}
		r.Matches++
		r.GoalsFor += gf
		r.GoalsAgainst += ga
		if gf > ga {
			r.Wins++
		} else if gf < ga {
			r.Losses++
		} else {
			r.Draws++
		}
	}
	var out []TeamRecord
	for _, r := range byKey {
		if r.Matches >= 5 {
			out = append(out, *r)
		}
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].WinRate() != out[j].WinRate() {
			return out[i].WinRate() > out[j].WinRate()
		}
		return out[i].Matches > out[j].Matches
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

// MostGoalsByTeam ranks teams by goals scored in a competition/season.
func (s *Store) MostGoalsByTeam(competition string, season, limit int) []TeamRecord {
	byKey := map[string]*TeamRecord{}
	for _, m := range s.Matches {
		if competition != "" && m.Competition != NormalizeCompetition(competition) {
			continue
		}
		if season != 0 && m.Season != season {
			continue
		}
		for _, e := range []struct {
			k, n   string
			gf, ga int
		}{{m.HomeKey, m.Home, m.HomeGoal, m.AwayGoal}, {m.AwayKey, m.Away, m.AwayGoal, m.HomeGoal}} {
			r := byKey[e.k]
			if r == nil {
				r = &TeamRecord{Team: e.n}
				byKey[e.k] = r
			}
			r.Matches++
			r.GoalsFor += e.gf
			r.GoalsAgainst += e.ga
			if e.gf > e.ga {
				r.Wins++
			} else if e.gf < e.ga {
				r.Losses++
			} else {
				r.Draws++
			}
		}
	}
	var out []TeamRecord
	for _, r := range byKey {
		out = append(out, *r)
	}
	sort.SliceStable(out, func(i, j int) bool { return out[i].GoalsFor > out[j].GoalsFor })
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

func (s *Store) ListCompetitions() []string {
	seen := map[string]bool{}
	for _, m := range s.Matches {
		seen[m.Competition] = true
	}
	out := make([]string, 0, len(seen))
	for c := range seen {
		out = append(out, c)
	}
	sort.Strings(out)
	return out
}

func (s *Store) ListTeams() []string {
	seen := map[string]string{} // key -> display
	for _, m := range s.Matches {
		seen[m.HomeKey] = m.Home
		seen[m.AwayKey] = m.Away
	}
	out := make([]string, 0, len(seen))
	for _, v := range seen {
		out = append(out, v)
	}
	sort.Strings(out)
	return out
}

var positionGroups = map[string][]string{
	"forward":     {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS", "LAM", "RAM", "CAM"},
	"forwards":    {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS", "LAM", "RAM", "CAM"},
	"attacker":    {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS", "LAM", "RAM", "CAM"},
	"defender":    {"CB", "LB", "RB", "LCB", "RCB", "LWB", "RWB", "CDM", "LDM", "RDM"},
	"defenders":   {"CB", "LB", "RB", "LCB", "RCB", "LWB", "RWB", "CDM", "LDM", "RDM"},
	"midfielder":  {"CM", "LM", "RM", "LCM", "RCM", "CAM", "CDM", "LAM", "RAM", "LDM", "RDM"},
	"midfielders": {"CM", "LM", "RM", "LCM", "RCM", "CAM", "CDM", "LAM", "RAM", "LDM", "RDM"},
	"goalkeeper":  {"GK"},
	"goalkeepers": {"GK"},
}

func positionMatches(p, want string) bool {
	want = strings.ToUpper(strings.TrimSpace(want))
	if want == "" {
		return true
	}
	if positions, ok := positionGroups[strings.ToLower(want)]; ok {
		for _, pp := range positions {
			if pp == p {
				return true
			}
		}
		return false
	}
	return p == want
}

type PlayerQuery struct {
	Name, Nationality, Club, Position string
	MinOverall                        int
	Limit                             int
}

func (s *Store) SearchPlayers(q PlayerQuery) []Player {
	var out []Player
	for _, p := range s.Players {
		if q.Name != "" && !strings.Contains(foldLower(p.Name), foldLower(q.Name)) {
			continue
		}
		if q.Nationality != "" && !strings.Contains(foldLower(p.Nationality), foldLower(q.Nationality)) {
			continue
		}
		if q.Club != "" && !strings.Contains(foldLower(p.Club), foldLower(q.Club)) {
			continue
		}
		if !positionMatches(p.Position, q.Position) {
			continue
		}
		if q.MinOverall != 0 && p.Overall < q.MinOverall {
			continue
		}
		out = append(out, p)
	}
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Overall != out[j].Overall {
			return out[i].Overall > out[j].Overall
		}
		return out[i].Name < out[j].Name
	})
	if q.Limit > 0 && len(out) > q.Limit {
		out = out[:q.Limit]
	}
	return out
}
