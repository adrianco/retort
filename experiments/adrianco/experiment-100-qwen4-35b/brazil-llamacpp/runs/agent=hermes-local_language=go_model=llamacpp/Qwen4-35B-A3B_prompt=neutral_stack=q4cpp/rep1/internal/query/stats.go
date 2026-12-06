package query

import (
	"math"
	"sort"
	"strings"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/normalize"
)

// TeamStatsFilter restricts a team's record. Venue is "home", "away" or
// "" / "all" for both.
type TeamStatsFilter struct {
	Competition string
	Source      string
	Season      int
	Venue       string
}

// TeamStats calculates the win/draw/loss record, goals for/against and win
// rate for one team over the filtered matches.
func (q *Querier) TeamStats(team string, f TeamStatsFilter) model.TeamStats {
	stats := model.TeamStats{Team: team, Venue: normalizeVenue(f.Venue)}
	venue := normalizeVenue(f.Venue)
	for _, m := range q.Matches {
		if f.Competition != "" && !normalize.CompetitionMatches(m.Competition, f.Competition) {
			continue
		}
		if f.Season > 0 && m.Season != f.Season {
			continue
		}
		if f.Source != "" && !strings.EqualFold(strings.TrimSpace(f.Source), m.Source) {
			continue
		}
		isHome := normalize.TeamMatches(team, m.HomeTeam)
		isAway := normalize.TeamMatches(team, m.AwayTeam)
		if !isHome && !isAway {
			continue
		}
		if venue == "home" && !isHome {
			continue
		}
		if venue == "away" && !isAway {
			continue
		}
		teamGoals, oppGoals := m.AwayGoals, m.HomeGoals
		if isHome {
			teamGoals, oppGoals = m.HomeGoals, m.AwayGoals
		}
		stats.Matches++
		stats.GoalsFor += teamGoals
		stats.GoalsAgainst += oppGoals
		switch {
		case teamGoals > oppGoals:
			stats.Wins++
		case teamGoals == oppGoals:
			stats.Draws++
		default:
			stats.Losses++
		}
	}
	if stats.Matches > 0 {
		stats.WinRate = round1(float64(stats.Wins) / float64(stats.Matches) * 100)
		stats.GoalsPerMatch = round1(float64(stats.GoalsFor) / float64(stats.Matches))
	}
	return stats
}

func normalizeVenue(v string) string {
	switch strings.ToLower(strings.TrimSpace(v)) {
	case "home", "away":
		return strings.ToLower(strings.TrimSpace(v))
	default:
		return "all"
	}
}

func round1(f float64) float64 { return math.Round(f*10) / 10 }

// Standings calculates a league table from raw match results for one
// competition and season (3 points for a win, 1 for a draw). Rows are
// sorted by points, then goal difference, then goals for, then name.
func (q *Querier) Standings(competition string, season int, source string) []model.StandingRow {
	type agg struct {
		display                     string
		played, wins, draws, losses int
		gf, ga, points              int
	}
	teams := map[string]*agg{}
	get := func(key, name string) *agg {
		if key == "" {
			key = normalize.NormalizeTeamKey(name)
		}
		if key == "" {
			return nil
		}
		a, ok := teams[key]
		if !ok {
			a = &agg{display: strings.TrimSpace(name)}
			teams[key] = a
		}
		return a
	}

	for _, m := range q.Matches {
		if competition != "" && !normalize.CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if source != "" && !strings.EqualFold(strings.TrimSpace(source), m.Source) {
			continue
		}
		h := get(m.HomeKey, m.HomeTeam)
		a := get(m.AwayKey, m.AwayTeam)
		if h == nil || a == nil {
			continue
		}
		h.played++
		a.played++
		h.gf += m.HomeGoals
		h.ga += m.AwayGoals
		a.gf += m.AwayGoals
		a.ga += m.HomeGoals
		switch {
		case m.HomeGoals > m.AwayGoals:
			h.wins++
			h.points += 3
			a.losses++
		case m.AwayGoals > m.HomeGoals:
			a.wins++
			a.points += 3
			h.losses++
		default:
			h.draws++
			a.draws++
			h.points++
			a.points++
		}
	}

	rows := make([]model.StandingRow, 0, len(teams))
	for _, a := range teams {
		rows = append(rows, model.StandingRow{
			Team:         a.display,
			Played:       a.played,
			Wins:         a.wins,
			Draws:        a.draws,
			Losses:       a.losses,
			GoalsFor:     a.gf,
			GoalsAgainst: a.ga,
			GoalDiff:     a.gf - a.ga,
			Points:       a.points,
		})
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
		return strings.ToLower(rows[i].Team) < strings.ToLower(rows[j].Team)
	})
	for i := range rows {
		rows[i].Rank = i + 1
	}
	return rows
}

// LeagueStats aggregates goals, averages and home/away win rates across
// all matches of a competition (optionally one season / source).
func (q *Querier) LeagueStats(competition string, season int, source string) model.LeagueStats {
	s := model.LeagueStats{Competition: competition, Season: season}
	for _, m := range q.Matches {
		if competition != "" && !normalize.CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if source != "" && !strings.EqualFold(strings.TrimSpace(source), m.Source) {
			continue
		}
		s.MatchesPlayed++
		s.TotalGoals += m.HomeGoals + m.AwayGoals
		s.HomeGoals += m.HomeGoals
		s.AwayGoals += m.AwayGoals
		switch m.Winner() {
		case "home":
			s.HomeWins++
		case "away":
			s.AwayWins++
		default:
			s.Draws++
		}
	}
	if s.MatchesPlayed > 0 {
		n := float64(s.MatchesPlayed)
		s.AvgGoalsPerMatch = math.Round(float64(s.TotalGoals)/n*100) / 100
		s.HomeWinRate = round1(float64(s.HomeWins) / n * 100)
		s.DrawRate = round1(float64(s.Draws) / n * 100)
		s.AwayWinRate = round1(float64(s.AwayWins) / n * 100)
	}
	return s
}

// BiggestWins returns matches with the largest victory margins, sorted by
// goal difference then total goals then date. Limit <= 0 returns all.
func (q *Querier) BiggestWins(competition string, season int, source string, limit int) []model.Match {
	out := make([]model.Match, 0, 64)
	for _, m := range q.Matches {
		if competition != "" && !normalize.CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if source != "" && !strings.EqualFold(strings.TrimSpace(source), m.Source) {
			continue
		}
		out = append(out, m)
	}
	sort.SliceStable(out, func(i, j int) bool {
		di, dj := out[i].GoalDiff(), out[j].GoalDiff()
		if di != dj {
			return di > dj
		}
		ti, tj := out[i].HomeGoals+out[i].AwayGoals, out[j].HomeGoals+out[j].AwayGoals
		if ti != tj {
			return ti > tj
		}
		return out[i].Date.Before(out[j].Date)
	})
	if limit > 0 && len(out) > limit {
		out = out[:limit]
	}
	return out
}

// ListTeams returns every team present in the (filtered) match data with
// its match count, sorted by count then name.
func (q *Querier) ListTeams(competition string, season int, source string) []model.TeamInfo {
	type entry struct {
		display string
		count   int
	}
	teams := map[string]*entry{}
	for _, m := range q.Matches {
		if competition != "" && !normalize.CompetitionMatches(m.Competition, competition) {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		if source != "" && !strings.EqualFold(strings.TrimSpace(source), m.Source) {
			continue
		}
		for _, side := range []struct{ key, name string }{{m.HomeKey, m.HomeTeam}, {m.AwayKey, m.AwayTeam}} {
			if side.key == "" {
				continue
			}
			e, ok := teams[side.key]
			if !ok {
				e = &entry{display: side.name}
				teams[side.key] = e
			}
			e.count++
		}
	}
	out := make([]model.TeamInfo, 0, len(teams))
	for _, e := range teams {
		out = append(out, model.TeamInfo{Team: e.display, Matches: e.count})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Matches != out[j].Matches {
			return out[i].Matches > out[j].Matches
		}
		return strings.ToLower(out[i].Team) < strings.ToLower(out[j].Team)
	})
	return out
}

// ListCompetitions summarises every competition in the match data with
// match counts and season ranges.
func (q *Querier) ListCompetitions() []model.CompetitionInfo {
	type entry struct {
		count    int
		min, max int
	}
	comps := map[string]*entry{}
	for _, m := range q.Matches {
		e, ok := comps[m.Competition]
		if !ok {
			e = &entry{min: m.Season, max: m.Season}
			comps[m.Competition] = e
		}
		e.count++
		if m.Season > 0 {
			if e.min == 0 || m.Season < e.min {
				e.min = m.Season
			}
			if m.Season > e.max {
				e.max = m.Season
			}
		}
	}
	out := make([]model.CompetitionInfo, 0, len(comps))
	for name, e := range comps {
		out = append(out, model.CompetitionInfo{
			Competition: name,
			Matches:     e.count,
			MinSeason:   e.min,
			MaxSeason:   e.max,
		})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Competition < out[j].Competition })
	return out
}
