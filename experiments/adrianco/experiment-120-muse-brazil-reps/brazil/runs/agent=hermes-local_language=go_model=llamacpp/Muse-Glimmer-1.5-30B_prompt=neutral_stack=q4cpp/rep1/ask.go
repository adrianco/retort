package main

import (
	"fmt"
	"regexp"
	"sort"
	"strings"
)

var yearRe = regexp.MustCompile(`\b(19|20)\d{2}\b`)
var rivals = [][2]string{
	{"Flamengo", "Fluminense"}, {"Palmeiras", "Sao Paulo"},
	{"Corinthians", "Palmeiras"}, {"Santos", "Palmeiras"},
	{"Gremio", "Internacional"}, {"Cruzeiro", "Atletico Mineiro"},
	{"Flamengo", "Vasco"}, {"Botafogo", "Flamengo"},
}

func (s *Store) competitionFromText(f string) string {
	switch {
	case strings.Contains(f, "libertadores"):
		return "Copa Libertadores"
	case strings.Contains(f, "copa do brasil"):
		return "Copa do Brasil"
	case strings.Contains(f, "brasileirao") || strings.Contains(f, "serie a") || strings.Contains(f, "campeonato brasileiro"):
		return "Brasileirao"
	}
	return ""
}

func (s *Store) findTeamsInText(f string) []string {
	// Longest canonical/alias names first so "Sao Paulo" beats "Sao".
	candidates := map[string]string{}
	for _, t := range s.ListTeams() {
		candidates[foldLower(t)] = t
	}
	for alias, canon := range teamAliases {
		if _, ok := candidates[alias]; !ok {
			candidates[alias] = canon
		}
	}
	type cand struct{ key, name string }
	var cs []cand
	for k, v := range candidates {
		cs = append(cs, cand{k, v})
	}
	sort.Slice(cs, func(i, j int) bool { return len(cs[i].key) > len(cs[j].key) })
	var found []string
	seen := map[string]bool{}
	work := f
	for _, c := range cs {
		if strings.Contains(work, c.key) && !seen[c.name] {
			found = append(found, c.name)
			seen[c.name] = true
			work = strings.ReplaceAll(work, c.key, " ")
		}
	}
	return found
}

func formatMatches(ms []Match, limit int) string {
	if len(ms) == 0 {
		return "No matches found."
	}
	if limit > 0 && len(ms) > limit {
		ms = ms[:limit]
	}
	var b strings.Builder
	for _, m := range ms {
		extra := ""
		if m.Round != "" {
			extra = fmt.Sprintf(" (Round %s)", m.Round)
		} else if m.Stage != "" {
			extra = fmt.Sprintf(" (%s)", m.Stage)
		}
		fmt.Fprintf(&b, "- %s: %s %d-%d %s (%s)%s\n", m.Date.Format("2006-01-02"), m.Home, m.HomeGoal, m.AwayGoal, m.Away, m.Competition, extra)
	}
	return b.String()
}

func formatPlayers(ps []Player, limit int) string {
	if len(ps) == 0 {
		return "No players found."
	}
	if limit > 0 && len(ps) > limit {
		ps = ps[:limit]
	}
	var b strings.Builder
	for i, p := range ps {
		fmt.Fprintf(&b, "%d. %s - Overall: %d, Position: %s, Club: %s, Nationality: %s\n", i+1, p.Name, p.Overall, p.Position, p.Club, p.Nationality)
	}
	return b.String()
}

func formatStandings(rows []StandingRow, competition string, season int) string {
	if len(rows) == 0 {
		return fmt.Sprintf("No standings available for %s %d.", competition, season)
	}
	var b strings.Builder
	fmt.Fprintf(&b, "%s %d standings:\n", competition, season)
	for _, r := range rows {
		suffix := ""
		if r.Position == 1 {
			suffix = " - Champion"
		}
		fmt.Fprintf(&b, "%d. %s - %d pts (%dW, %dD, %dL) GF %d GA %d\n", r.Position, r.Team, r.Points, r.Wins, r.Draws, r.Losses, r.GoalsFor, r.GoalsAgainst)
		_ = suffix
	}
	return b.String()
}

// Ask answers a natural-language question using the query engine.
// It is a heuristic router, not an LLM: patterns are ordered most-specific
// first and fall back to team/player search.
func (s *Store) Ask(question string) string {
	f := foldLower(question)
	season := 0
	if m := yearRe.FindString(f); m != "" {
		fmt.Sscan(m, &season)
	}
	comp := s.competitionFromText(f)
	teams := s.findTeamsInText(f)

	switch {
	case strings.Contains(f, "standings") || strings.Contains(f, "who won") || strings.Contains(f, "champion") || strings.Contains(f, "who was the winner"):
		if comp == "" {
			comp = "Brasileirao"
		}
		return formatStandings(s.Standings(comp, season), comp, season)
	case strings.Contains(f, "biggest win") || strings.Contains(f, "biggest victories") || strings.Contains(f, "largest win"):
		return fmt.Sprintf("Biggest wins:\n%s", formatMatches(s.BiggestWins(comp, season, 10), 10))
	case strings.Contains(f, "average goals") || strings.Contains(f, "goals per match"):
		st := s.CompetitionStats(comp, season)
		return fmt.Sprintf("%s %d: %d matches, %.2f goals per match, home win rate %.1f%%, draw rate %.1f%%, away win rate %.1f%%.",
			st.Competition, st.Season, st.Matches, st.AverageGoals, st.HomeWinRate*100, st.DrawRate*100, st.AwayWinRate*100)
	case strings.Contains(f, "best home") || strings.Contains(f, "best away"):
		recs := s.BestRecords(strings.Contains(f, "home"), comp, season, 10)
		var b strings.Builder
		for i, r := range recs {
			fmt.Fprintf(&b, "%d. %s - %.1f%% win rate (%dW %dD %dL, %d matches)\n", i+1, r.Team, r.WinRate()*100, r.Wins, r.Draws, r.Losses, r.Matches)
		}
		return b.String()
	case strings.Contains(f, "most goals") && len(teams) == 0:
		if comp == "" {
			comp = "Brasileirao"
		}
		recs := s.MostGoalsByTeam(comp, season, 10)
		var b strings.Builder
		for i, r := range recs {
			fmt.Fprintf(&b, "%d. %s - %d goals (%dW %dD %dL)\n", i+1, r.Team, r.GoalsFor, r.Wins, r.Draws, r.Losses)
		}
		return b.String()
	case strings.Contains(f, "highest-rated") || strings.Contains(f, "top-rated") || strings.Contains(f, "highest rated") || strings.Contains(f, "top players") || strings.Contains(f, "best players"):
		if len(teams) > 0 {
			return fmt.Sprintf("Top-rated players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerQuery{Club: teams[0], Limit: 10}), 10))
		}
		return fmt.Sprintf("Top-rated players:\n%s", formatPlayers(s.SearchPlayers(PlayerQuery{Limit: 10}), 10))
	case strings.Contains(f, "brazilian players") || strings.Contains(f, "brazil players"):
		if len(teams) > 0 {
			return fmt.Sprintf("Brazilian players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Club: teams[0], Limit: 20}), 20))
		}
		return fmt.Sprintf("Top-rated Brazilian players:\n%s", formatPlayers(s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 20}), 20))
	case strings.Contains(f, "who is ") || strings.Contains(f, "find ") && len(teams) == 0 && (strings.Contains(f, "player") || strings.Contains(f, "gabriel") || strings.Contains(f, "neymar")):
		// Extract a quoted name if present, else try known-name words.
		name := ""
		if i := strings.Index(question, "\""); i >= 0 {
			if j := strings.Index(question[i+1:], "\""); j > 0 {
				name = question[i+1 : i+1+j]
			}
		}
		if name == "" && strings.Contains(f, "who is ") {
			name = strings.TrimSpace(question[strings.Index(foldLower(question), "who is ")+len("who is "):])
			name = strings.TrimRight(name, "?!. ")
		}
		if name != "" {
			if ps := s.SearchPlayers(PlayerQuery{Name: name, Limit: 5}); len(ps) > 0 {
				return formatPlayers(ps, 5)
			}
			return fmt.Sprintf("No player found matching %q in the FIFA dataset.", name)
		}
		return fmt.Sprintf("Top players:\n%s", formatPlayers(s.SearchPlayers(PlayerQuery{Limit: 10}), 10))
	case strings.Contains(f, "derby") || strings.Contains(f, "derbies"):
		var out []Match
		for _, pair := range rivals {
			out = append(out, s.SearchMatches(MatchQuery{Team: pair[0], Opponent: pair[1], Season: season})...)
		}
		sort.SliceStable(out, func(i, j int) bool { return out[i].Date.Before(out[j].Date) })
		return fmt.Sprintf("Derby matches (season %d):\n%s", season, formatMatches(out, 20))
	case strings.Contains(f, "last play") || strings.Contains(f, "most recent") || strings.Contains(f, "latest") || strings.Contains(f, "last match"):
		if len(teams) >= 2 {
			ms := s.SearchMatches(MatchQuery{Team: teams[0], Opponent: teams[1]})
			if len(ms) == 0 {
				return fmt.Sprintf("No matches found between %s and %s.", teams[0], teams[1])
			}
			latest := ms[len(ms)-1]
			return fmt.Sprintf("Most recent %s vs %s: %s: %s %d-%d %s (%s).", teams[0], teams[1], latest.Date.Format("2006-01-02"), latest.Home, latest.HomeGoal, latest.AwayGoal, latest.Away, latest.Competition)
		}
		if len(teams) == 1 {
			ms := s.SearchMatches(MatchQuery{Team: teams[0]})
			if len(ms) == 0 {
				return fmt.Sprintf("No matches found for %s.", teams[0])
			}
			latest := ms[len(ms)-1]
			return fmt.Sprintf("Most recent match for %s: %s: %s %d-%d %s (%s).", teams[0], latest.Date.Format("2006-01-02"), latest.Home, latest.HomeGoal, latest.AwayGoal, latest.Away, latest.Competition)
		}
		return "Please mention a team to find its most recent match."
	case (strings.Contains(f, " vs ") || strings.Contains(f, " versus ") || strings.Contains(f, "head-to-head") || strings.Contains(f, "head to head") || strings.Contains(f, "compare")) && len(teams) >= 2:
		h := s.HeadToHead(teams[0], teams[1], comp, season)
		return fmt.Sprintf("%s vs %s: %s %d wins, %s %d wins, %d draws (%d matches, goals %d-%d).\n%s",
			h.TeamA, h.TeamB, h.TeamA, h.WinsA, h.TeamB, h.WinsB, h.Draws, h.Matches, h.GoalsA, h.GoalsB, formatMatches(h.Results, 10))
	case strings.Contains(f, "home record") && len(teams) >= 1:
		if comp == "" {
			comp = "Brasileirao"
		}
		r := s.TeamStats(teams[0], comp, season, true, false)
		return fmt.Sprintf("%s home record (%s %d): %d matches, %dW %dD %dL, GF %d GA %d, win rate %.1f%%.", r.Team, comp, season, r.Matches, r.HomeWins, r.HomeDraws, r.HomeLosses, r.HomeGoalsFor, r.HomeGoalsAgainst, float64(r.HomeWins)/max1(r.Matches)*100)
	case strings.Contains(f, "away record") && len(teams) >= 1:
		if comp == "" {
			comp = "Brasileirao"
		}
		r := s.TeamStats(teams[0], comp, season, false, true)
		return fmt.Sprintf("%s away record (%s %d): %d matches, %dW %dD %dL, GF %d GA %d, win rate %.1f%%.", r.Team, comp, season, r.Matches, r.AwayWins, r.AwayDraws, r.AwayLosses, r.AwayGoalsFor, r.AwayGoalsAgainst, float64(r.AwayWins)/max1(r.Matches)*100)
	case strings.Contains(f, "players play for") || strings.Contains(f, "players at") || strings.Contains(f, "which players") || strings.Contains(f, "forwards from") || strings.Contains(f, "squad"):
		if len(teams) > 0 {
			pos := ""
			if strings.Contains(f, "forward") {
				pos = "forward"
			} else if strings.Contains(f, "defender") {
				pos = "defender"
			} else if strings.Contains(f, "midfielder") {
				pos = "midfielder"
			}
			return fmt.Sprintf("Players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerQuery{Club: teams[0], Position: pos, Limit: 20}), 20))
		}
	case strings.Contains(f, "competitions has") || strings.Contains(f, "competitions did") || strings.Contains(f, "played in"):
		if len(teams) > 0 {
			seen := map[string]bool{}
			for _, m := range s.SearchMatches(MatchQuery{Team: teams[0]}) {
				seen[m.Competition] = true
			}
			var cs []string
			for c := range seen {
				cs = append(cs, c)
			}
			sort.Strings(cs)
			return fmt.Sprintf("%s has played in: %s.", teams[0], strings.Join(cs, ", "))
		}
	case strings.Contains(f, "matches did") || strings.Contains(f, "matches play") || strings.Contains(f, "played in 20") || strings.Contains(f, "matches for") || len(teams) >= 1:
		if len(teams) >= 1 {
			ms := s.SearchMatches(MatchQuery{Team: teams[0], Competition: comp, Season: season})
			return fmt.Sprintf("Matches for %s (season %d):\n%s", teams[0], season, formatMatches(ms, 20))
		}
	}
	return fmt.Sprintf("I could not parse that question. Try tools: search_matches, head_to_head, team_stats, standings, search_players, competition_stats, biggest_wins, ask. Loaded %d matches and %d players.", len(s.Matches), len(s.Players))
}

func max1(n int) float64 {
	if n <= 0 {
		return 1
	}
	return float64(n)
}
