package main

import (
	"fmt"
	"sort"
	"strings"
)

func dateLabel(m Match) string {
	if m.HasDate {
		return m.Date.Format("2006-01-02")
	}
	return fmt.Sprintf("season %d", m.Season)
}

func roundLabel(m Match) string {
	switch {
	case m.Stage != "":
		return m.Stage
	case m.Round != "":
		return "round " + m.Round
	default:
		return ""
	}
}

func FormatMatch(m Match) string {
	s := fmt.Sprintf("%s: %s %d-%d %s (%s)", dateLabel(m), m.HomeTeam, m.HomeGoals, m.AwayGoals, m.AwayTeam, m.Competition)
	if r := roundLabel(m); r != "" {
		s += " " + r
	}
	return s
}

func FormatMatches(matches []Match, heading string) string {
	var b strings.Builder
	if heading != "" {
		b.WriteString(heading + "\n")
	}
	if len(matches) == 0 {
		b.WriteString("No matches found.\n")
		return b.String()
	}
	for _, m := range matches {
		b.WriteString("- " + FormatMatch(m) + "\n")
	}
	return b.String()
}

func FormatHeadToHead(h HeadToHead) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Head-to-head: %s vs %s\n", h.TeamA, h.TeamB)
	fmt.Fprintf(&b, "%s %d wins, %s %d wins, %d draws (%d matches)\n", h.TeamA, h.WinsA, h.TeamB, h.WinsB, h.Draws, h.Matches)
	b.WriteString(FormatMatches(h.MatchesList, ""))
	return b.String()
}

func FormatTeamStats(r TeamStatsResult) string {
	venue := "all matches"
	if r.HomeOnly {
		venue = "home"
	}
	if r.AwayOnly {
		venue = "away"
	}
	scope := venue
	if r.Season != 0 {
		scope += fmt.Sprintf(" in %d", r.Season)
	}
	if r.Competition != "" {
		scope += " " + CanonicalCompetition(r.Competition)
	}
	return fmt.Sprintf("%s %s:\n- Matches: %d\n- Wins: %d, Draws: %d, Losses: %d\n- Goals For: %d, Goals Against: %d\n- Win rate: %.1f%%\n",
		r.Team, scope, r.Matches, r.Wins, r.Draws, r.Losses, r.GoalsFor, r.GoalsAgainst, r.WinRate)
}

func FormatStandings(st []Standing, competition string, season int) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%d %s Final Standings (calculated from matches):\n", season, CanonicalCompetition(competition))
	for i, s := range st {
		line := fmt.Sprintf("%d. %s - %d pts (%dW, %dD, %dL)", i+1, s.Team, s.Points, s.Wins, s.Draws, s.Losses)
		if i == 0 {
			line += " - Champion"
		}
		b.WriteString(line + "\n")
	}
	return b.String()
}

func FormatCompetitionStats(r CompetitionStatsResult) string {
	scope := CanonicalCompetition(r.Competition)
	if r.Season != 0 {
		scope = fmt.Sprintf("%s %d", scope, r.Season)
	}
	return fmt.Sprintf("%s:\n- Matches: %d\n- Goals: %d\n- Average goals per match: %.2f\n- Home win rate: %.1f%%\n- Away win rate: %.1f%%\n- Draw rate: %.1f%%\n",
		scope, r.Matches, r.Goals, r.AvgGoals, r.HomeWinRate, r.AwayWinRate, r.DrawRate)
}

func FormatPlayer(p Player) string {
	s := fmt.Sprintf("%s - Overall: %d, Potential: %d, Position: %s, Club: %s, Nationality: %s", p.Name, p.Overall, p.Potential, p.Position, p.Club, p.Nationality)
	if p.Age > 0 {
		s += fmt.Sprintf(", Age: %d", p.Age)
	}
	return s
}

func FormatPlayers(ps []Player, heading string) string {
	var b strings.Builder
	if heading != "" {
		b.WriteString(heading + "\n")
	}
	if len(ps) == 0 {
		b.WriteString("No players found.\n")
		return b.String()
	}
	for i, p := range ps {
		b.WriteString(fmt.Sprintf("%d. %s\n", i+1, FormatPlayer(p)))
	}
	return b.String()
}

func FormatBiggestWins(ms []Match, competition string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Biggest victories in %s:\n", CanonicalCompetition(competition))
	for i, m := range ms {
		fmt.Fprintf(&b, "%d. %s\n", i+1, FormatMatch(m))
	}
	if len(ms) == 0 {
		b.WriteString("No matches found.\n")
	}
	return b.String()
}

func FormatBestRecord(list []TeamStatsResult, away bool) string {
	venue := "home"
	if away {
		venue = "away"
	}
	var b strings.Builder
	fmt.Fprintf(&b, "Best %s records:\n", venue)
	for i, r := range list {
		fmt.Fprintf(&b, "%d. %s - %.1f%% win rate (%dW, %dD, %dL, %d matches)\n", i+1, r.Team, r.WinRate, r.Wins, r.Draws, r.Losses, r.Matches)
	}
	if len(list) == 0 {
		b.WriteString("No teams with enough matches.\n")
	}
	return b.String()
}

func sortedKeys(m map[string]int) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}
