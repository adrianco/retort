// Package query implements the knowledge-graph query layer over the loaded
// datasets: match search, head-to-head records, team statistics, calculated
// league standings, league-wide statistics and player search.
package query

import (
	"sort"
	"strings"
	"time"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/normalize"
)

// Querier answers questions against in-memory match and player data.
type Querier struct {
	Matches []model.Match
	Players []model.Player
}

// New builds a Querier.
func New(matches []model.Match, players []model.Player) *Querier {
	return &Querier{Matches: matches, Players: players}
}

// MatchFilter selects matches. Zero/empty fields are ignored. Team and
// Opponent use lenient name matching ("Palmeiras" matches "Palmeiras-SP").
type MatchFilter struct {
	Team        string
	Opponent    string
	Competition string
	Source      string // exact CSV file name, e.g. "Brasileirao_Matches.csv"
	Season      int
	DateFrom    *time.Time
	DateTo      *time.Time
	Limit       int
}

// SearchMatches returns matches matching the filter, sorted by date.
// A Limit <= 0 means no limit is applied by this layer (the MCP tool layer
// applies a default).
func (q *Querier) SearchMatches(f MatchFilter) []model.Match {
	out := make([]model.Match, 0, 64)
	for _, m := range q.Matches {
		if !passesCommon(m, f) {
			continue
		}
		if !passesTeams(m, f.Team, f.Opponent) {
			continue
		}
		out = append(out, m)
	}
	sortMatchesByDate(out)
	if f.Limit > 0 && len(out) > f.Limit {
		out = out[:f.Limit]
	}
	return out
}

func passesCommon(m model.Match, f MatchFilter) bool {
	if f.Competition != "" && !normalize.CompetitionMatches(m.Competition, f.Competition) {
		return false
	}
	if f.Season > 0 && m.Season != f.Season {
		return false
	}
	if f.Source != "" && !strings.EqualFold(strings.TrimSpace(f.Source), m.Source) {
		return false
	}
	if f.DateFrom != nil && !f.DateFrom.IsZero() && m.Date.Before(*f.DateFrom) {
		return false
	}
	if f.DateTo != nil && !f.DateTo.IsZero() && m.Date.After(*f.DateTo) {
		return false
	}
	return true
}

func passesTeams(m model.Match, team, opponent string) bool {
	switch {
	case team != "" && opponent != "":
		homeIsTeam := normalize.TeamMatches(team, m.HomeTeam)
		awayIsTeam := normalize.TeamMatches(team, m.AwayTeam)
		if homeIsTeam {
			return normalize.TeamMatches(opponent, m.AwayTeam)
		}
		if awayIsTeam {
			return normalize.TeamMatches(opponent, m.HomeTeam)
		}
		return false
	case team != "":
		return normalize.TeamMatches(team, m.HomeTeam) || normalize.TeamMatches(team, m.AwayTeam)
	case opponent != "":
		return normalize.TeamMatches(opponent, m.HomeTeam) || normalize.TeamMatches(opponent, m.AwayTeam)
	}
	return true
}

func sortMatchesByDate(ms []model.Match) {
	sort.SliceStable(ms, func(i, j int) bool {
		a, b := ms[i], ms[j]
		if !a.Date.Equal(b.Date) {
			return a.Date.Before(b.Date)
		}
		if a.Competition != b.Competition {
			return a.Competition < b.Competition
		}
		return a.HomeTeam < b.HomeTeam
	})
}

// HeadToHead returns every match between teamA and teamB (optionally
// restricted by competition/season/source/date), with the aggregate record
// counted from teamA's perspective.
func (q *Querier) HeadToHead(teamA, teamB string, f MatchFilter) model.HeadToHead {
	h := model.HeadToHead{
		TeamA:   teamA,
		TeamB:   teamB,
		Matches: []model.Match{},
	}
	for _, m := range q.Matches {
		if !passesCommon(m, f) {
			continue
		}
		aHome := normalize.TeamMatches(teamA, m.HomeTeam)
		aAway := normalize.TeamMatches(teamA, m.AwayTeam)
		bHome := normalize.TeamMatches(teamB, m.HomeTeam)
		bAway := normalize.TeamMatches(teamB, m.AwayTeam)

		aGoals, bGoals := m.AwayGoals, m.HomeGoals
		switch {
		case aHome && bAway:
			aGoals, bGoals = m.HomeGoals, m.AwayGoals
		case aAway && bHome:
			// already swapped above
		default:
			continue
		}
		h.Total++
		h.TeamAGoals += aGoals
		h.TeamBGoals += bGoals
		switch {
		case aGoals > bGoals:
			h.TeamAWins++
		case bGoals > aGoals:
			h.TeamBWins++
		default:
			h.Draws++
		}
		h.Matches = append(h.Matches, m)
	}
	sortMatchesByDate(h.Matches)
	return h
}
