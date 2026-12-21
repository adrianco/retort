package main

import (
	"fmt"
	"strings"
)

func formatMatch(m Match) string {
	s := fmt.Sprintf("%s: %s %d-%d %s (%s)", m.Date.Format("2006-01-02"), m.HomeTeam, m.HomeGoals, m.AwayGoals, m.AwayTeam, m.Competition)
	if m.Round != "" {
		s += " Round " + m.Round
	}
	if m.Stage != "" {
		s += " [" + m.Stage + "]"
	}
	if m.Venue != "" {
		s += " @ " + m.Venue
	}
	return s
}

func formatMatches(ms []Match) string {
	if len(ms) == 0 {
		return "No matches found."
	}
	var b strings.Builder
	for i, m := range ms {
		fmt.Fprintf(&b, "%d. %s\n", i+1, formatMatch(m))
	}
	return strings.TrimRight(b.String(), "\n")
}

func formatTeamStats(st TeamStats) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s", st.Team)
	if st.Season != 0 {
		fmt.Fprintf(&b, " (%d", st.Season)
	}
	if st.Competition != "" {
		fmt.Fprintf(&b, " %s", st.Competition)
	}
	if st.Season != 0 || st.Competition != "" {
		b.WriteString(")")
	}
	fmt.Fprintf(&b, ":\n- Matches: %d\n- Wins: %d, Draws: %d, Losses: %d\n- Goals For: %d, Goals Against: %d\n- Points: %d\n- Win rate: %.1f%%", st.Matches, st.Wins, st.Draws, st.Losses, st.GoalsFor, st.GoalsAgainst, st.Points, st.WinRate*100)
	if st.Home != nil {
		fmt.Fprintf(&b, "\n- Home: %d matches (%dW %dD %dL), %d goals for, %d against, %.1f%% win rate", st.Home.Matches, st.Home.Wins, st.Home.Draws, st.Home.Losses, st.Home.GoalsFor, st.Home.GoalsAgainst, st.Home.WinRate*100)
	}
	if st.Away != nil {
		fmt.Fprintf(&b, "\n- Away: %d matches (%dW %dD %dL), %d goals for, %d against, %.1f%% win rate", st.Away.Matches, st.Away.Wins, st.Away.Draws, st.Away.Losses, st.Away.GoalsFor, st.Away.GoalsAgainst, st.Away.WinRate*100)
	}
	return b.String()
}

func formatStandings(rows []StandingRow, competition string, season int) string {
	if len(rows) == 0 {
		return "No standings available for the requested competition/season."
	}
	var b strings.Builder
	if season != 0 && competition != "" {
		fmt.Fprintf(&b, "%d %s Final Standings (calculated from matches):\n", season, competition)
	} else {
		fmt.Fprintf(&b, "Standings (calculated from matches):\n")
	}
	for _, r := range rows {
		fmt.Fprintf(&b, "%d. %s - %d pts (%dW, %dD, %dL) GD %+d GF %d\n", r.Rank, r.Team, r.Points, r.Wins, r.Draws, r.Losses, r.GoalDiff, r.GoalsFor)
	}
	return strings.TrimRight(b.String(), "\n")
}

func formatPlayers(ps []Player) string {
	if len(ps) == 0 {
		return "No players found."
	}
	var b strings.Builder
	for i, p := range ps {
		fmt.Fprintf(&b, "%d. %s - Overall: %d, Potential: %d, Position: %s, Club: %s, Nationality: %s, Age: %d\n", i+1, p.Name, p.Overall, p.Potential, p.Position, p.Club, p.Nationality, p.Age)
	}
	return strings.TrimRight(b.String(), "\n")
}

func formatDatasetStats(d DatasetStats) string {
	return fmt.Sprintf("%s %d:\n- Matches: %d\n- Goals: %d (%.2f per match)\n- Home wins: %d (%.1f%%), Draws: %d (%.1f%%), Away wins: %d (%.1f%%)\n- Top-scoring team: %s (%d goals)", orEmpty(d.Competition, "All competitions"), d.Season, d.Matches, d.Goals, d.AvgGoals, d.HomeWins, d.HomeWinRate*100, d.Draws, d.DrawRate*100, d.AwayWins, d.AwayWinRate*100, d.TopScoringTeam, d.TopScoringGoals)
}

func orEmpty(s, fallback string) string {
	if s == "" {
		return fallback
	}
	return s
}
