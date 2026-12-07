package store

import (
	"fmt"
	"sort"
	"strings"
)

// stageOrder sorts knockout stages in tournament order.
func stageOrder(name string) int {
	switch strings.ToLower(name) {
	case "group stage":
		return 0
	case "round of 16":
		return 1
	case "quarterfinals":
		return 2
	case "semifinals":
		return 3
	case "final":
		return 4
	default:
		return 5
	}
}

// formatDate renders a match date, marking unplayed fixtures.
func formatDate(m Match) string {
	if !m.HasDate {
		return "date unknown"
	}
	return m.Date.Format("2006-01-02")
}

// FormatMatchLine renders one match in the spec's style:
// "2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Round 22)".
// Unplayed fixtures render as "Home vs Away (tag — not played)".
func (s *Store) FormatMatchLine(m Match) string {
	if !m.Played {
		return fmt.Sprintf("%s: %s vs %s (%s — not played)",
			formatDate(m), s.DisplayTeam(m.HomeTeam), s.DisplayTeam(m.AwayTeam),
			s.competitionTag(m))
	}
	return fmt.Sprintf("%s: %s %d-%d %s (%s)",
		formatDate(m), s.DisplayTeam(m.HomeTeam), m.HomeGoals, m.AwayGoals,
		s.DisplayTeam(m.AwayTeam), s.competitionTag(m))
}

// competitionTag renders the competition/round/stage suffix of a match line:
// "Brasileirão Round 22", "Copa do Brasil Final", "Copa Libertadores group stage".
func (s *Store) competitionTag(m Match) string {
	parts := []string{m.Competition}
	if m.Stage != "" {
		parts = append(parts, titleCaseStage(m.Stage))
	} else if m.Round != "" {
		label := "Round " + m.Round
		if m.Group == GroupCup && s.IsFinal(m) {
			label = "Final"
		}
		parts = append(parts, label)
	} else if m.Season > 0 {
		parts = append(parts, fmt.Sprint(m.Season))
	}
	return strings.Join(parts, " ")
}

// titleCaseStage capitalizes a Libertadores stage name for display
// ("group stage" -> "Group Stage", "final" -> "Final").
func titleCaseStage(stage string) string {
	words := strings.Fields(stage)
	for i, w := range words {
		if w == "" {
			continue
		}
		words[i] = strings.ToUpper(w[:1]) + w[1:]
	}
	return strings.Join(words, " ")
}

// FormatMatchList renders a list of matches with a header and truncation note.
func (s *Store) FormatMatchList(matches []Match, total int, limit int, header string) string {
	var b strings.Builder
	b.WriteString(header)
	b.WriteString("\n")
	if len(matches) == 0 {
		b.WriteString("(no matches found)")
		return b.String()
	}
	for _, m := range matches {
		b.WriteString("- ")
		b.WriteString(s.FormatMatchLine(m))
		b.WriteString("\n")
	}
	if total > len(matches) {
		b.WriteString(fmt.Sprintf("... (%d more matches in dataset)\n", total-len(matches)))
	}
	return b.String()
}

// FormatRecord renders a team record in the spec's style.
func FormatRecord(r *Record, scopeLabel string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s%s:\n", r.Team, scopeLabel)
	fmt.Fprintf(&b, "- Matches: %d\n", r.Matches)
	fmt.Fprintf(&b, "- Wins: %d, Draws: %d, Losses: %d\n", r.Wins, r.Draws, r.Losses)
	fmt.Fprintf(&b, "- Goals For: %d, Goals Against: %d\n", r.GoalsFor, r.GoalsAgainst)
	fmt.Fprintf(&b, "- Win rate: %.1f%%\n", r.WinRate)
	if r.HomeMatches > 0 && r.AwayMatches > 0 {
		fmt.Fprintf(&b, "- Home: %d matches, %dW %dD %dL, %d GF / %d GA\n",
			r.HomeMatches, r.HomeWins, r.HomeDraws, r.HomeLosses, r.HomeGF, r.HomeGA)
		fmt.Fprintf(&b, "- Away: %d matches, %dW %dD %dL, %d GF / %d GA\n",
			r.AwayMatches, r.AwayWins, r.AwayDraws, r.AwayLosses, r.AwayGF, r.AwayGA)
	}
	if r.Unplayed > 0 {
		fmt.Fprintf(&b, "- (plus %d unplayed/postponed fixture(s) in the dataset)\n", r.Unplayed)
	}
	if r.Matches == 0 {
		b.WriteString("- no played matches match this filter\n")
	}
	return b.String()
}

// FormatH2H renders the head-to-head in the spec's style:
//
//	Flamengo vs Fluminense (Fla-Flu derby):
//	- 2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Round 22)
//	- ... (15 more matches in dataset)
//
//	Head-to-head in dataset: Flamengo 12 wins, Fluminense 8 wins, 7 draws
func (s *Store) FormatH2H(h *H2H) string {
	var b strings.Builder
	header := fmt.Sprintf("%s vs %s", h.TeamA, h.TeamB)
	if ann := s.DerbyAnnotation(h.TeamACanon, h.TeamBCanon); ann != "" {
		header += fmt.Sprintf(" (%s)", ann)
	}
	fmt.Fprintf(&b, "%s:\n", header)
	for _, m := range h.Matches {
		b.WriteString("- ")
		b.WriteString(s.FormatMatchLine(m))
		b.WriteString("\n")
	}
	if h.TotalMeetings > len(h.Matches) {
		fmt.Fprintf(&b, "- ... (%d more matches in dataset)\n", h.TotalMeetings-len(h.Matches))
	}
	if h.LastMeeting != "" {
		fmt.Fprintf(&b, "\nLast meeting: %s\n", h.LastMeeting)
	}
	fmt.Fprintf(&b, "Head-to-head in dataset: %s %d wins, %s %d wins, %d draws",
		h.TeamA, h.WinsA, h.TeamB, h.WinsB, h.Draws)
	if h.GoalsA+h.GoalsB > 0 {
		fmt.Fprintf(&b, " (goals: %s %d, %s %d)", h.TeamA, h.GoalsA, h.TeamB, h.GoalsB)
	}
	b.WriteString("\n")
	if len(h.Competitions) > 0 {
		parts := make([]string, 0, len(h.Competitions))
		for comp, n := range h.Competitions {
			parts = append(parts, fmt.Sprintf("%s (%d)", comp, n))
		}
		fmt.Fprintf(&b, "Competitions: %s\n", strings.Join(parts, ", "))
	}
	if h.Unplayed > 0 {
		fmt.Fprintf(&b, "(plus %d unplayed/postponed fixture(s))\n", h.Unplayed)
	}
	return b.String()
}

// FormatTable renders a league table in the spec's style:
//
//	2019 Brasileirão Final Standings (calculated from matches):
//	1. Flamengo - 90 pts (28W, 6D, 4L) - Champion
//	2. Santos - 74 pts (22W, 8D, 8L)
func FormatTable(t *Table) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%d %s Final Standings (calculated from matches):\n",
		t.Season, t.Competition)
	for _, r := range t.Rows {
		note := ""
		if r.Pos == 1 {
			note = " - Champion"
		}
		fmt.Fprintf(&b, "%d. %s - %d pts (%dW, %dD, %dL)%s\n",
			r.Pos, r.Team, r.Pts, r.W, r.D, r.L, note)
	}
	// Supplementary analysis (answers "most goals", "best defense", relegation).
	if len(t.Rows) > 0 {
		topAttack := t.Rows[0]
		bestDefense := t.Rows[0]
		for _, r := range t.Rows[1:] {
			if r.GF > topAttack.GF {
				topAttack = r
			}
			if r.GA < bestDefense.GA {
				bestDefense = r
			}
		}
		fmt.Fprintf(&b, "\nMost goals scored: %s (%d)\n", topAttack.Team, topAttack.GF)
		fmt.Fprintf(&b, "Best defense: %s (%d conceded)\n", bestDefense.Team, bestDefense.GA)
	}
	if t.RelegationNote != "" {
		fmt.Fprintf(&b, "\n%s\n", t.RelegationNote)
	}
	return b.String()
}

// FormatCupResult renders a knockout season summary (stages, finals, champion).
func (s *Store) FormatCupResult(c *CupResult) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%d %s:\n", c.Season, c.Competition)
	if len(c.Stages) > 0 {
		b.WriteString("Stages:\n")
		stages := make([]StageInfo, len(c.Stages))
		copy(stages, c.Stages)
		sort.SliceStable(stages, func(i, j int) bool {
			return stageOrder(stages[i].Name) < stageOrder(stages[j].Name)
		})
		for _, st := range stages {
			noun := "matches"
			if st.Matches == 1 {
				noun = "match"
			}
			fmt.Fprintf(&b, "- %s: %d %s\n", st.Name, st.Matches, noun)
		}
	}
	if len(c.Finals) > 0 {
		label := "Final:"
		if len(c.Finals) > 1 {
			label = "Finals (two-legged):"
		}
		b.WriteString(label + "\n")
		for _, m := range c.Finals {
			b.WriteString("- ")
			b.WriteString(s.FormatMatchLine(m))
			b.WriteString("\n")
		}
	}
	if c.Champion != "" {
		fmt.Fprintf(&b, "\nChampion: %s (%s)\n", c.Champion, c.ChampionNote)
	} else if c.ChampionNote != "" {
		fmt.Fprintf(&b, "\nChampion: %s\n", c.ChampionNote)
	}
	return b.String()
}

// FormatPlayer renders one player in the spec's style:
// "1. Neymar Jr - Overall: 92, Position: LW, Club: Paris Saint-Germain".
func FormatPlayer(rank int, p Player) string {
	return fmt.Sprintf("%d. %s - Overall: %d, Position: %s, Club: %s",
		rank, p.Name, p.Overall, p.Position, p.Club)
}

// FormatPlayerList renders a player search result set.
func FormatPlayerList(players []Player, total int, limit int, filterDesc string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s — %d player(s) found", filterDesc, total)
	if total > limit && limit > 0 && total > len(players) {
		fmt.Fprintf(&b, " (showing top %d)", len(players))
	}
	b.WriteString(":\n")
	if len(players) == 0 {
		b.WriteString("(no players found)\n")
		return b.String()
	}
	for i, p := range players {
		b.WriteString(FormatPlayer(i+1, p))
		b.WriteString("\n")
	}
	return b.String()
}

// FormatSummary renders aggregate statistics.
func (s *Store) FormatSummary(sum *Summary) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Statistics — %s:\n", sum.Scope)
	fmt.Fprintf(&b, "- Matches: %d (%d played, %d unplayed)\n", sum.Matches, sum.Played, sum.Matches-sum.Played)
	if sum.Played > 0 {
		fmt.Fprintf(&b, "- Total goals: %d\n", sum.TotalGoals)
		fmt.Fprintf(&b, "- Average goals per match: %.2f\n", sum.AvgGoals)
		fmt.Fprintf(&b, "- Home win rate: %.1f%% (%d home wins, %d draws, %d away wins)\n",
			sum.HomeWinRate, sum.HomeWins, sum.Draws, sum.AwayWins)
	}
	if len(sum.TopAttacks) > 0 {
		b.WriteString("- Top attacks (goals scored):\n")
		for i, t := range sum.TopAttacks {
			fmt.Fprintf(&b, "  %d. %s: %d goals in %d matches\n", i+1, t.Team, t.Goals, t.Matches)
		}
	}
	if sum.BestHome != nil {
		fmt.Fprintf(&b, "- Best home record: %s (%.1f%% win rate, %dW in %d)\n",
			sum.BestHome.Team, sum.BestHome.WinRate, sum.BestHome.W, sum.BestHome.P)
	}
	if sum.BestAway != nil {
		fmt.Fprintf(&b, "- Best away record: %s (%.1f%% win rate, %dW in %d)\n",
			sum.BestAway.Team, sum.BestAway.WinRate, sum.BestAway.W, sum.BestAway.P)
	}
	if len(sum.BiggestWins) > 0 {
		b.WriteString("Biggest victories:\n")
		for i, m := range sum.BiggestWins {
			fmt.Fprintf(&b, "%d. %s\n", i+1, s.FormatMatchLine(m))
		}
	}
	if sum.Team != "" && len(sum.TeamTrend) > 0 {
		fmt.Fprintf(&b, "\n%s — season by season:\n", sum.Team)
		for _, t := range sum.TeamTrend {
			fmt.Fprintf(&b, "- %d: %d matches, %dW %dD %dL, %d GF / %d GA\n",
				t.Season, t.Matches, t.Wins, t.Draws, t.Losses, t.GoalsFor, t.GoalsAgainst)
		}
	}
	return b.String()
}

// FormatCompetitions renders competition coverage.
func FormatCompetitions(infos []CompInfo, fileStats []*FileStats) string {
	var b strings.Builder
	b.WriteString("Competitions and data coverage:\n")
	for _, info := range infos {
		seasons := "all seasons"
		if info.MinSeason > 0 {
			seasons = fmt.Sprintf("%d-%d", info.MinSeason, info.MaxSeason)
		}
		fmt.Fprintf(&b, "- %s: %d matches (%d played), seasons %s; sources: %s\n",
			info.Name, info.Matches, info.Played, seasons, strings.Join(info.Sources, ", "))
	}
	if len(fileStats) > 0 {
		b.WriteString("\nSource files:\n")
		for _, fs := range fileStats {
			fmt.Fprintf(&b, "- %s: %d rows (%d played, %d unplayed)\n",
				fs.Path, fs.Rows, fs.Played, fs.Unplayed)
		}
	}
	return b.String()
}

// FormatDerbies renders derby fixtures grouped by rivalry.
func (s *Store) FormatDerbies(matches []DerbyMatch, total int) string {
	var b strings.Builder
	b.WriteString("Derby matches (traditional rivalries):\n")
	if len(matches) == 0 {
		b.WriteString("(no derby matches found for this filter)\n")
		return b.String()
	}
	currentLabel := ""
	for _, dm := range matches {
		if dm.Label != currentLabel {
			currentLabel = dm.Label
			fmt.Fprintf(&b, "\n%s:\n", currentLabel)
		}
		b.WriteString("- ")
		b.WriteString(s.FormatMatchLine(dm.Match))
		b.WriteString("\n")
	}
	if total > len(matches) {
		fmt.Fprintf(&b, "\n... (%d more derby matches in dataset)\n", total-len(matches))
	}
	return b.String()
}
