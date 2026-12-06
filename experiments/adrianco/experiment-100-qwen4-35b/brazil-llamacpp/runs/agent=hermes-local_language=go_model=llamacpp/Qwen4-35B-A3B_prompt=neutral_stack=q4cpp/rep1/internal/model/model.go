// Package model defines the core data types shared by the CSV loaders
// (internal/data), the query engine (internal/query) and the MCP tool
// layer (internal/mcp).
package model

import "time"

// Competition names assigned by the loaders. The BR-Football dataset keeps
// its own tournament values ("Serie A", "Serie B", "Serie C",
// "Copa do Brasil").
const (
	CompBrasileirao  = "Brasileirão"
	CompCopaDoBrasil = "Copa do Brasil"
	CompLibertadores = "Copa Libertadores"
	CompHistorico    = "Brasileirão (2003-2019)"
)

// Match is a single football match from any of the source datasets.
// HomeKey/AwayKey hold pre-computed normalized team keys so query filters
// do not re-normalize on every comparison.
type Match struct {
	Competition string    `json:"competition"`
	Season      int       `json:"season"`
	Date        time.Time `json:"date"`
	HomeTeam    string    `json:"home_team"`
	AwayTeam    string    `json:"away_team"`
	HomeGoals   int       `json:"home_goals"`
	AwayGoals   int       `json:"away_goals"`
	Round       string    `json:"round,omitempty"`
	Stage       string    `json:"stage,omitempty"`
	Source      string    `json:"source"`
	HomeKey     string    `json:"-"`
	AwayKey     string    `json:"-"`

	// Extended statistics, only populated from BR-Football-Dataset.csv.
	HomeCorners int `json:"home_corners,omitempty"`
	AwayCorners int `json:"away_corners,omitempty"`
	HomeShots   int `json:"home_shots,omitempty"`
	AwayShots   int `json:"away_shots,omitempty"`
}

// GoalDiff returns the absolute margin of victory.
func (m Match) GoalDiff() int {
	d := m.HomeGoals - m.AwayGoals
	if d < 0 {
		return -d
	}
	return d
}

// Winner returns "home", "away" or "draw".
func (m Match) Winner() string {
	switch {
	case m.HomeGoals > m.AwayGoals:
		return "home"
	case m.AwayGoals > m.HomeGoals:
		return "away"
	default:
		return "draw"
	}
}

// Player is one row of the FIFA player database (relevant columns only).
type Player struct {
	ID           string `json:"id"`
	Name         string `json:"name"`
	Age          int    `json:"age"`
	Nationality  string `json:"nationality"`
	Overall      int    `json:"overall"`
	Potential    int    `json:"potential"`
	Club         string `json:"club"`
	Position     string `json:"position"`
	JerseyNumber int    `json:"jersey_number,omitempty"`
	Height       string `json:"height,omitempty"`
	Weight       string `json:"weight,omitempty"`
}

// TeamStats is an aggregated win/draw/loss record for one team.
type TeamStats struct {
	Team          string  `json:"team"`
	Venue         string  `json:"venue"` // "home", "away" or "all"
	Matches       int     `json:"matches"`
	Wins          int     `json:"wins"`
	Draws         int     `json:"draws"`
	Losses        int     `json:"losses"`
	GoalsFor      int     `json:"goals_for"`
	GoalsAgainst  int     `json:"goals_against"`
	WinRate       float64 `json:"win_rate_percent"`
	GoalsPerMatch float64 `json:"goals_per_match"`
}

// StandingRow is one row of a calculated league table.
type StandingRow struct {
	Rank         int    `json:"rank"`
	Team         string `json:"team"`
	Played       int    `json:"played"`
	Wins         int    `json:"wins"`
	Draws        int    `json:"draws"`
	Losses       int    `json:"losses"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
	GoalDiff     int    `json:"goal_diff"`
	Points       int    `json:"points"`
}

// HeadToHead aggregates every match between two teams, counted from
// team A's perspective.
type HeadToHead struct {
	TeamA      string  `json:"team_a"`
	TeamB      string  `json:"team_b"`
	Total      int     `json:"total"`
	TeamAWins  int     `json:"team_a_wins"`
	Draws      int     `json:"draws"`
	TeamBWins  int     `json:"team_b_wins"`
	TeamAGoals int     `json:"team_a_goals"`
	TeamBGoals int     `json:"team_b_goals"`
	Matches    []Match `json:"matches"`
}

// LeagueStats aggregates statistics across all matches of a competition.
type LeagueStats struct {
	Competition      string  `json:"competition"`
	Season           int     `json:"season,omitempty"`
	MatchesPlayed    int     `json:"matches_played"`
	TotalGoals       int     `json:"total_goals"`
	AvgGoalsPerMatch float64 `json:"avg_goals_per_match"`
	HomeWins         int     `json:"home_wins"`
	Draws            int     `json:"draws"`
	AwayWins         int     `json:"away_wins"`
	HomeGoals        int     `json:"home_goals"`
	AwayGoals        int     `json:"away_goals"`
	HomeWinRate      float64 `json:"home_win_rate_percent"`
	DrawRate         float64 `json:"draw_rate_percent"`
	AwayWinRate      float64 `json:"away_win_rate_percent"`
}

// TeamInfo is a team appearing in the match data with its match count.
type TeamInfo struct {
	Team    string `json:"team"`
	Matches int    `json:"matches"`
}

// CompetitionInfo summarises one competition present in the data.
type CompetitionInfo struct {
	Competition string `json:"competition"`
	Matches     int    `json:"matches"`
	MinSeason   int    `json:"min_season"`
	MaxSeason   int    `json:"max_season"`
}
