package mcpserver

import (
	"fmt"
	"sort"
	"strings"

	"brazilian-soccer-mcp/internal/query"
)

// Text formatting helpers. The MCP text content mirrors the answer styles
// shown in the specification (match lists with dates and scores, records with
// win/draw/loss lines, standings tables, ranked player lists).

func formatSearchMatches(res query.SearchMatchesResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Match search: %s\n", res.Query)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	if res.Total == 0 {
		if len(res.Suggestions) > 0 {
			fmt.Fprintf(&b, "Similar teams in the dataset: %s\n", strings.Join(res.Suggestions, ", "))
		}
		return b.String()
	}
	fmt.Fprintf(&b, "Found %d match(es), showing %d (most recent first):\n", res.Total, res.Shown)
	for _, m := range res.Matches {
		fmt.Fprintf(&b, "- %s: %s", m.Date, formatScoreLine(m))
		if m.Derby != "" {
			fmt.Fprintf(&b, " (%s derby)", m.Derby)
		}
		fmt.Fprintf(&b, " [%s", m.CompetitionDisplay)
		if m.Season > 0 {
			fmt.Fprintf(&b, ", season %d", m.Season)
		}
		if m.Round != "" {
			fmt.Fprintf(&b, ", round %s", m.Round)
		}
		if m.Stage != "" {
			fmt.Fprintf(&b, ", %s", m.Stage)
		}
		fmt.Fprintf(&b, "] (%s)", m.Source)
		if m.Note != "" {
			fmt.Fprintf(&b, " — %s", m.Note)
		}
		b.WriteByte('\n')
	}
	if res.HeadToHead != nil {
		h := res.HeadToHead
		fmt.Fprintf(&b, "\nHead-to-head in dataset: %s %d wins, %s %d wins, %d draws\n",
			h.TeamA, h.AWins, h.TeamB, h.BWins, h.Draws)
	}
	return b.String()
}

func formatScoreLine(m query.MatchView) string {
	if m.GoalsValid {
		return fmt.Sprintf("%s %d-%d %s", m.HomeTeam, m.HomeGoals, m.AwayGoals, m.AwayTeam)
	}
	return fmt.Sprintf("%s ?-%s (score missing in source)", m.HomeTeam, m.AwayTeam)
}

func formatH2H(res query.H2HResult) string {
	var b strings.Builder
	s := res.Summary
	fmt.Fprintf(&b, "Head-to-head: %s vs %s\n", s.TeamA, s.TeamB)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	fmt.Fprintf(&b, "Matches in dataset: %d (%d with valid scores)\n", res.Total, s.Total)
	fmt.Fprintf(&b, "%s %d wins, %s %d wins, %d draws\n", s.TeamA, s.AWins, s.TeamB, s.BWins, s.Draws)
	fmt.Fprintf(&b, "Goals: %s %d, %s %d\n", s.TeamA, s.AGoals, s.TeamB, s.BGoals)
	if s.FirstMeeting != "" {
		fmt.Fprintf(&b, "First meeting: %s, most recent: %s\n", s.FirstMeeting, s.LastMeeting)
	}
	if len(res.Matches) > 0 {
		fmt.Fprintf(&b, "\nMatches (showing %d of %d, most recent first):\n", res.Shown, res.Total)
		for _, m := range res.Matches {
			fmt.Fprintf(&b, "- %s: %s [%s%s] (%s)\n", m.Date, formatScoreLine(m), m.CompetitionDisplay,
				seasonSuffix(m.Season), m.Source)
		}
	}
	return b.String()
}

func seasonSuffix(season int) string {
	if season > 0 {
		return fmt.Sprintf(", season %d", season)
	}
	return ""
}

func formatTeamStats(res query.TeamStatsResult) string {
	var b strings.Builder
	if res.Note != "" {
		fmt.Fprintf(&b, "%s\n", res.Note)
		if len(res.Suggestions) > 0 {
			fmt.Fprintf(&b, "Similar teams in the dataset: %s\n", strings.Join(res.Suggestions, ", "))
		}
		if res.Matches == 0 {
			return b.String()
		}
	}
	fmt.Fprintf(&b, "%s — %s:\n", res.Team, res.Scope)
	fmt.Fprintf(&b, "- Matches: %d", res.Matches)
	if res.Impaired > 0 {
		fmt.Fprintf(&b, " (%d with missing scores excluded from results)", res.Impaired)
	}
	b.WriteByte('\n')
	fmt.Fprintf(&b, "- Wins: %d, Draws: %d, Losses: %d\n", res.Wins, res.Draws, res.Losses)
	fmt.Fprintf(&b, "- Goals For: %d, Goals Against: %d\n", res.GoalsFor, res.GoalsAgainst)
	fmt.Fprintf(&b, "- Points: %d, Win rate: %.1f%%\n", res.Points, res.WinRate)
	if res.GoalsPerMatch > 0 {
		fmt.Fprintf(&b, "- Goals per match: %.2f\n", res.GoalsPerMatch)
	}
	fmt.Fprintf(&b, "- Home: %d matches, %dW %dD %dL, %d GF / %d GA (%.1f%% win rate)\n",
		res.Home.Matches, res.Home.Wins, res.Home.Draws, res.Home.Losses,
		res.Home.GoalsFor, res.Home.GoalsAgainst, res.Home.WinRate)
	fmt.Fprintf(&b, "- Away: %d matches, %dW %dD %dL, %d GF / %d GA (%.1f%% win rate)\n",
		res.Away.Matches, res.Away.Wins, res.Away.Draws, res.Away.Losses,
		res.Away.GoalsFor, res.Away.GoalsAgainst, res.Away.WinRate)
	if len(res.Form) > 0 {
		fmt.Fprintf(&b, "- Form (last %d, most recent first): %s\n", len(res.Form), strings.Join(res.Form, " "))
	}
	if len(res.ByCompetition) > 0 {
		b.WriteString("- By competition:\n")
		for _, c := range res.ByCompetition {
			fmt.Fprintf(&b, "  - %s: %d matches, %dW %dD %dL, %d GF / %d GA\n",
				c.Display, c.Matches, c.Wins, c.Draws, c.Losses, c.GoalsFor, c.GoalsAgainst)
		}
	}
	if len(res.BySeason) > 1 {
		b.WriteString("- By season:\n")
		for _, s := range res.BySeason {
			fmt.Fprintf(&b, "  - %d: %d matches, %dW %dD %dL, %d GF / %d GA\n",
				s.Season, s.Matches, s.Wins, s.Draws, s.Losses, s.GoalsFor, s.GoalsAgainst)
		}
	}
	return b.String()
}

func formatStandings(res query.StandingsResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%d %s — final standings (calculated from %s):\n", res.Season, res.Display, res.Source)
	for _, r := range res.Rows {
		champ := ""
		if r.Champion {
			champ = " — Champion"
		}
		fmt.Fprintf(&b, "%d. %s — %d pts (%dW %dD %dL, GF %d GA %d GD %+d)%s\n",
			r.Rank, r.Team, r.Points, r.Wins, r.Draws, r.Losses,
			r.GoalsFor, r.GoalsAgainst, r.GoalDiff, champ)
	}
	if res.Note != "" {
		fmt.Fprintf(&b, "\nNote: %s", res.Note)
	}
	return b.String()
}

func formatCupSummary(res query.CupSummaryResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s season %d — round/stage structure (from %s):\n", res.Display, res.Season, res.Source)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	for _, p := range res.Phases {
		label := ""
		if p.Final {
			label = " [FINAL]"
		}
		dates := ""
		if p.DateFrom != "" {
			dates = fmt.Sprintf(" (%s%s)", p.DateFrom, dateRangeSuffix(p.DateFrom, p.DateTo))
		}
		fmt.Fprintf(&b, "- %s: %d match(es)%s%s\n", p.Phase, p.Matches, label, dates)
		for _, m := range p.Fixtures {
			fmt.Fprintf(&b, "  - %s: %s\n", m.Date, formatScoreLine(m))
		}
	}
	if res.Champion != "" {
		fmt.Fprintf(&b, "\nChampion: %s\n", res.Champion)
	}
	return b.String()
}

func dateRangeSuffix(from, to string) string {
	if to != "" && to != from {
		return " to " + to
	}
	return ""
}

func formatCompetitionStats(res query.CompetitionStatsResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Statistics — %s:\n", res.Scope)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	fmt.Fprintf(&b, "- Matches: %d (%d with valid scores)\n", res.Matches, res.Matches-res.ImpairedMatches)
	if res.Matches-res.ImpairedMatches > 0 {
		fmt.Fprintf(&b, "- Average goals per match: %.2f (home %.2f, away %.2f)\n",
			res.AvgGoalsPerMatch, res.AvgHomeGoals, res.AvgAwayGoals)
		fmt.Fprintf(&b, "- Home win rate: %.1f%%, Draws: %.1f%%, Away win rate: %.1f%%\n",
			res.HomeWinRate, res.DrawRate, res.AwayWinRate)
		fmt.Fprintf(&b, "- Results: %d home wins, %d draws, %d away wins\n",
			res.HomeWins, res.Draws, res.AwayWins)
	}
	if len(res.BiggestWins) > 0 {
		b.WriteString("- Biggest wins:\n")
		for _, m := range res.BiggestWins {
			fmt.Fprintf(&b, "  - %s: %s [%s%s] (%s)\n", m.Date, formatScoreLine(m),
				m.CompetitionDisplay, seasonSuffix(m.Season), m.Source)
		}
	}
	if len(res.HighestScoring) > 0 {
		b.WriteString("- Highest-scoring matches:\n")
		for _, m := range res.HighestScoring {
			fmt.Fprintf(&b, "  - %s: %s [%s%s] (%s)\n", m.Date, formatScoreLine(m),
				m.CompetitionDisplay, seasonSuffix(m.Season), m.Source)
		}
	}
	if len(res.TopTeams) > 0 {
		b.WriteString("- Top scoring teams:\n")
		for _, t := range res.TopTeams {
			fmt.Fprintf(&b, "  - %s: %d goals in %d matches (%.2f/match), %d conceded\n",
				t.Team, t.GoalsFor, t.Matches, t.GoalsPerMatch, t.GoalsAgainst)
		}
	}
	for _, section := range []struct {
		title string
		rows  []query.VenueRecord
	}{
		{"Best home records", res.BestHome},
		{"Best away records", res.BestAway},
	} {
		if len(section.rows) == 0 {
			continue
		}
		fmt.Fprintf(&b, "- %s (by win rate):\n", section.title)
		for _, v := range section.rows {
			fmt.Fprintf(&b, "  - %s: %d matches, %dW %dD %dL, %d GF / %d GA (%.1f%% win rate)\n",
				v.Team, v.Matches, v.Wins, v.Draws, v.Losses, v.GoalsFor, v.GoalsAgainst, v.WinRate)
		}
	}
	return b.String()
}

func formatCompareSeasons(res query.CompareSeasonsResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Season comparison — %s:\n", res.Display)
	for _, s := range res.Seasons {
		if s.Season == 0 {
			fmt.Fprintf(&b, "- Season: no data\n")
			continue
		}
		fmt.Fprintf(&b, "\n%d (from %s):\n", s.Season, s.Source)
		fmt.Fprintf(&b, "- Matches: %d, average goals per match: %.2f\n", s.Matches, s.AvgGoalsPerMatch)
		fmt.Fprintf(&b, "- Home win rate: %.1f%%, Draws: %.1f%%, Away win rate: %.1f%%\n",
			s.HomeWinRate, s.DrawRate, s.AwayWinRate)
		if s.Champion != "" {
			fmt.Fprintf(&b, "- Champion: %s (%d pts)\n", s.Champion, s.ChampionPoints)
		}
		for _, t := range s.TopTeams {
			fmt.Fprintf(&b, "  - %d. %s — %d pts (%dW %dD %dL)\n", t.Rank, t.Team, t.Points, t.Wins, t.Draws, t.Losses)
		}
	}
	if res.Note != "" {
		fmt.Fprintf(&b, "\nNote: %s", res.Note)
	}
	return b.String()
}

func formatDerbyMatches(res query.DerbyMatchesResult) string {
	var b strings.Builder
	if res.Rivalry != "" {
		fmt.Fprintf(&b, "Derby matches — %s:\n", res.Rivalry)
	} else {
		b.WriteString("Derby matches between traditional rivals (all rivalries):\n")
	}
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	fmt.Fprintf(&b, "Found %d match(es), showing %d:\n", res.Total, res.Shown)
	for _, m := range res.Matches {
		fmt.Fprintf(&b, "- %s: %s [%s%s] (%s)\n", m.Date, formatScoreLine(m),
			m.CompetitionDisplay, seasonSuffix(m.Season), m.Source)
	}
	if len(res.Rivalries) > 0 {
		b.WriteString("\nKnown rivalries (matches in dataset):\n")
		for _, r := range res.Rivalries {
			fmt.Fprintf(&b, "- %s (%s): %s x %s — %d match(es)\n", r.Name, r.ID, r.TeamADisplay, r.TeamBDisplay, r.Matches)
		}
	}
	return b.String()
}

func formatListRivalries(rivalries []query.Rivalry) string {
	var b strings.Builder
	b.WriteString("Traditional Brazilian rivalries (derbies) tracked by this server:\n")
	for _, r := range rivalries {
		fmt.Fprintf(&b, "- %s [%s]: %s x %s — %d match(es) in dataset\n",
			r.Name, r.ID, r.TeamADisplay, r.TeamBDisplay, r.Matches)
		fmt.Fprintf(&b, "  %s\n", r.Description)
	}
	return b.String()
}

func formatListTeams(res query.ListTeamsResult) string {
	var b strings.Builder
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	fmt.Fprintf(&b, "Teams in the dataset (canonical names; %d total, showing %d):\n", res.Total, res.Shown)
	for _, t := range res.Teams {
		fmt.Fprintf(&b, "- %s", t.DisplayName)
		if t.States != "" {
			fmt.Fprintf(&b, " (states seen: %s)", t.States)
		}
		fmt.Fprintf(&b, ": %d match(es)", t.Matches)
		if t.GoalsFor > 0 || t.GoalsAgainst > 0 {
			fmt.Fprintf(&b, ", %d GF / %d GA", t.GoalsFor, t.GoalsAgainst)
		}
		if t.FirstSeen != "" {
			fmt.Fprintf(&b, " (%s to %s)", t.FirstSeen, t.LastSeen)
		}
		if t.Competitions != "" {
			fmt.Fprintf(&b, " — %s", t.Competitions)
		}
		b.WriteByte('\n')
	}
	return b.String()
}

func formatListCompetitions(res query.ListCompetitionsResult) string {
	var b strings.Builder
	b.WriteString("Competitions in the dataset:\n")
	for _, c := range res.Competitions {
		kind := "league"
		if c.Type == "cup" {
			kind = "cup (knockout)"
		}
		fmt.Fprintf(&b, "- %s [%s]: %s, %d match(es), seasons %s\n",
			c.Display, c.ID, kind, c.Matches, c.Seasons)
		fmt.Fprintf(&b, "  sources: %s\n", c.Sources)
		if len(c.Stages) > 0 {
			fmt.Fprintf(&b, "  stages: %s\n", strings.Join(c.Stages, ", "))
		}
	}
	if res.Note != "" {
		fmt.Fprintf(&b, "\nNote: %s", res.Note)
	}
	return b.String()
}

func formatDatasetInfo(res query.DatasetInfoResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Brazilian soccer datasets loaded from %s\n", res.DataDir)
	fmt.Fprintf(&b, "Total: %d matches, %d players, %d canonical teams, seasons %s\n",
		res.TotalMatches, res.TotalPlayers, res.TotalTeams, res.SeasonRange)
	fmt.Fprintf(&b, "In-memory load took %d ms.\n\nFiles:\n", res.LoadDurationMs)
	for _, f := range res.Files {
		fmt.Fprintf(&b, "- %s: %d rows (%d records kept, %d impaired)\n  %s\n",
			f.File, f.Rows, f.Kept, f.Impaired, f.Description)
	}
	fmt.Fprintf(&b, "\nCompetitions: %s\n", strings.Join(res.Competitions, "; "))
	b.WriteString("\nData quality notes:\n")
	for i, n := range res.Notes {
		fmt.Fprintf(&b, "%d. %s\n", i+1, n)
	}
	return b.String()
}

func formatPlayerSearch(res query.PlayerSearchResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Player search: %s\n", res.Query)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	if res.Total == 0 {
		return b.String()
	}
	fmt.Fprintf(&b, "Found %d player(s), showing %d:\n", res.Total, res.Shown)
	for i, p := range res.Players {
		fmt.Fprintf(&b, "%d. %s\n", i+1, p.Line)
	}
	return b.String()
}

func formatPlayerDetails(res query.PlayerDetailsResult) string {
	var b strings.Builder
	if !res.Found {
		fmt.Fprintf(&b, "Player not found: %s\n", res.Query)
		if res.Note != "" {
			fmt.Fprintf(&b, "%s\n", res.Note)
		}
		return b.String()
	}
	p := res.Player
	fmt.Fprintf(&b, "%s\n", p.Line)
	fmt.Fprintf(&b, "- ID: %d\n", p.ID)
	if len(res.Attributes) > 0 {
		b.WriteString("- Attributes:\n")
		for _, k := range sortedKeys(res.Attributes) {
			if v := res.Attributes[k]; v != "" && v != "0" {
				fmt.Fprintf(&b, "  - %s: %s\n", strings.ReplaceAll(k, "_", " "), v)
			}
		}
	}
	if len(res.Skills) > 0 {
		b.WriteString("- Skill ratings:\n")
		keys := sortedKeysInt(res.Skills)
		for _, k := range keys {
			fmt.Fprintf(&b, "  - %s: %d", k, res.Skills[k])
		}
		b.WriteByte('\n')
	}
	if len(res.Similar) > 0 {
		b.WriteString("\nPlayers with similar names:\n")
		for _, s := range res.Similar {
			fmt.Fprintf(&b, "- %s\n", s.Line)
		}
	}
	return b.String()
}

func sortedKeys(m map[string]string) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

func sortedKeysInt(m map[string]int) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

func formatClubProfile(res query.ClubProfileResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Club profile: %s\n", res.Query)
	if res.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", res.Note)
	}
	if len(res.MatchedClubs) > 0 {
		fmt.Fprintf(&b, "\nFIFA dataset club name(s): %s\n", strings.Join(res.MatchedClubs, ", "))
	}
	fmt.Fprintf(&b, "FIFA players: %d", res.PlayerCount)
	if res.AvgOverall > 0 {
		fmt.Fprintf(&b, " (average overall rating: %.1f)", res.AvgOverall)
	}
	b.WriteByte('\n')
	if len(res.TopPlayers) > 0 {
		b.WriteString("Top players:\n")
		for i, p := range res.TopPlayers {
			fmt.Fprintf(&b, "%d. %s\n", i+1, p.Line)
		}
	}
	if res.Record != nil {
		b.WriteString("\nMatch record (all competitions in dataset):\n")
		b.WriteString(formatTeamStats(*res.Record))
	}
	if len(res.RecentMatches) > 0 {
		fmt.Fprintf(&b, "\nMost recent matches:\n")
		for _, m := range res.RecentMatches {
			fmt.Fprintf(&b, "- %s: %s [%s%s] (%s)\n", m.Date, formatScoreLine(m),
				m.CompetitionDisplay, seasonSuffix(m.Season), m.Source)
		}
	}
	if len(res.Suggestions) > 0 {
		fmt.Fprintf(&b, "\nSimilar teams in the dataset: %s\n", strings.Join(res.Suggestions, ", "))
	}
	return b.String()
}
