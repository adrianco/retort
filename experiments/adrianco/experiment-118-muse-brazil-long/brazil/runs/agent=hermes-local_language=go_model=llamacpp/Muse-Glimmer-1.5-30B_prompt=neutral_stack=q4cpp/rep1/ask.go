package main

import (
	"fmt"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// Known team display names used for NL extraction (longest first).
var knownTeams = []string{
	"Atletico Mineiro", "Atletico Paranaense", "Athletico Paranaense", "Fluminense",
	"Palmeiras", "Corinthians", "Flamengo", "Santos", "Gremio", "Grêmio", "Botafogo",
	"Vasco da Gama", "Vasco", "Internacional", "Cruzeiro", "Sao Paulo", "São Paulo",
	"Coritiba", "Fortaleza", "Bahia", "Ceara", "Ceará", "Goias", "Goiás", "America",
	"Sport Recife", "Sport", "Chapecoense", "Ponte Preta", "Vitoria", "Vitória",
	"Athletico-PR", "Athletico", "Atletico Goianiense", "Avai", "Avaí", "Juventude",
	"Treze", "Gremio FBPA", "Boca Juniors", "River Plate",
}

var rivalPairs = [][2]string{
	{"Flamengo", "Fluminense"}, {"Palmeiras", "Santos"}, {"Corinthians", "Palmeiras"},
	{"Sao Paulo", "Palmeiras"}, {"Sao Paulo", "Corinthians"}, {"Gremio", "Internacional"},
	{"Atletico Mineiro", "Cruzeiro"}, {"Bahia", "Vitoria"}, {"Flamengo", "Vasco da Gama"},
	{"Botafogo", "Fluminense"}, {"Corinthians", "Santos"}, {"Athletico Paranaense", "Coritiba"},
}

func findYear(q string) int {
	for _, m := range regexp.MustCompile(`\b(19|20)\d{2}\b`).FindAllString(q, -1) {
		if n, err := strconv.Atoi(m); err == nil && n >= 2000 && n <= 2030 {
			return n
		}
	}
	return 0
}

func findTeams(q string) []string {
	var found []string
	seen := map[string]bool{}
	// Try longest names first so "Sao Paulo" wins over shorter fragments.
	sorted := append([]string{}, knownTeams...)
	sort.Slice(sorted, func(i, j int) bool { return len(sorted[i]) > len(sorted[j]) })
	lower := strings.ToLower(q)
	for _, t := range sorted {
		if strings.Contains(lower, strings.ToLower(t)) && !seen[NormalizeTeam(t)] {
			seen[NormalizeTeam(t)] = true
			found = append(found, t)
		}
	}
	return found
}

func findCompetition(q string) string {
	nq := NormalizeText(q)
	for _, key := range []string{"copa libertadores", "libertadores", "copa do brasil", "brasileirao", "campeonato brasileiro", "serie a", "serie b", "serie c"} {
		if strings.Contains(nq, key) {
			if c := CanonicalCompetition(key); c != "" {
				return c
			}
		}
	}
	return ""
}

func (s *Store) Ask(question string) string {
	q := strings.TrimSpace(question)
	nq := NormalizeText(q)
	year := findYear(q)
	comp := findCompetition(q)
	teams := findTeams(q)

	switch {
	case strings.Contains(nq, "who won") || strings.Contains(nq, "winner") || strings.Contains(nq, "champion"):
		c := comp
		if c == "" {
			c = "Brasileirão"
		}
		rows := s.Standings(c, year)
		if len(rows) == 0 {
			return fmt.Sprintf("No standings data for %s %d.", c, year)
		}
		return fmt.Sprintf("%s won the %d %s (calculated from matches):\n%s", rows[0].Team, year, c, formatStandings(rows, c, year))
	case strings.Contains(nq, "relegated"):
		c := comp
		if c == "" {
			c = "Brasileirão"
		}
		rows := s.Standings(c, year)
		if len(rows) < 4 {
			return fmt.Sprintf("Not enough standings data for %s %d to determine relegation.", c, year)
		}
		bottom := rows[len(rows)-4:]
		var names []string
		for _, r := range bottom {
			names = append(names, fmt.Sprintf("%s (%d pts)", r.Team, r.Points))
		}
		return fmt.Sprintf("Bottom four in %d %s (typically relegated): %s\n\n%s", year, c, strings.Join(names, ", "), formatStandings(rows, c, year))
	case strings.Contains(nq, "average goals") || strings.Contains(nq, "goals per match"):
		return formatDatasetStats(s.DatasetStats(comp, year))
	case strings.Contains(nq, "biggest win") || strings.Contains(nq, "biggest victories") || strings.Contains(nq, "largest win"):
		return fmt.Sprintf("Biggest victories (%s %d):\n%s", orEmpty(comp, "all competitions"), year, formatMatches(s.BiggestWins(comp, year, 10)))
	case strings.Contains(nq, "best home record") || strings.Contains(nq, "home record") && len(teams) == 0:
		if st, ok := s.BestHomeRecord(5, comp, year); ok {
			return fmt.Sprintf("Best home record (min 5 home matches, %s %d):\n%s", orEmpty(comp, "all competitions"), year, formatTeamStats(st))
		}
		return "Not enough home matches to determine a best home record."
	case strings.Contains(nq, "best away record"):
		if st, ok := s.bestAwayRecord(5, comp, year); ok {
			return fmt.Sprintf("Best away record (min 5 away matches, %s %d):\n%s", orEmpty(comp, "all competitions"), year, formatTeamStats(st))
		}
		return "Not enough away matches to determine a best away record."
	case strings.Contains(nq, "scored the most") || strings.Contains(nq, "most goals") || strings.Contains(nq, "top scorer") || strings.Contains(nq, "top-scoring"):
		d := s.DatasetStats(comp, year)
		return fmt.Sprintf("%s scored the most goals in %s %d: %d goals across %d matches.", d.TopScoringTeam, orEmpty(comp, "all competitions"), year, d.TopScoringGoals, d.Matches)
	case strings.Contains(nq, "standings") || strings.Contains(nq, "league table"):
		return formatStandings(s.Standings(comp, year), comp, year)
	case strings.Contains(nq, "derby") || strings.Contains(nq, "derbies"):
		season := year
		if season == 0 {
			season = 2023
		}
		var ms []Match
		for _, p := range rivalPairs {
			ms = append(ms, s.SearchMatches(MatchFilter{Team: p[0], Opponent: p[1], Season: season, Limit: 100})...)
		}
		sort.SliceStable(ms, func(i, j int) bool { return ms[i].Date.Before(ms[j].Date) })
		return fmt.Sprintf("Derby matches in %d (%d found):\n%s", season, len(ms), formatMatches(ms))
	case strings.Contains(nq, "compare") && len(teams) >= 2:
		h := s.HeadToHead(teams[0], teams[1], comp, year, 10)
		return fmt.Sprintf("Head-to-head: %s %d wins, %s %d wins, %d draws (%d total matches)\n\n%s\n\n%s", h.Team1, h.Team1Wins, h.Team2, h.Team2Wins, h.Draws, h.Total, formatMatches(h.Matches), formatTeamStats(s.TeamStats(teams[0], year, comp, false, false))+"\n"+formatTeamStats(s.TeamStats(teams[1], year, comp, false, false)))
	case strings.Contains(nq, "last play") || strings.Contains(nq, "last match") || strings.Contains(nq, "most recent") || strings.Contains(nq, "vs") || strings.Contains(nq, "head-to-head") || strings.Contains(nq, "between"):
		if len(teams) >= 2 {
			h := s.HeadToHead(teams[0], teams[1], comp, year, 20)
			if strings.Contains(nq, "last") || strings.Contains(nq, "most recent") {
				if len(h.Matches) == 0 {
					return fmt.Sprintf("No matches between %s and %s found.", teams[0], teams[1])
				}
				last := h.Matches[len(h.Matches)-1]
				return fmt.Sprintf("Most recent match: %s. Head-to-head: %s %d wins, %s %d wins, %d draws.", formatMatch(last), h.Team1, h.Team1Wins, h.Team2, h.Team2Wins, h.Draws)
			}
			return fmt.Sprintf("%s vs %s: %s %d wins, %s %d wins, %d draws (%d total)\n\n%s", teams[0], teams[1], h.Team1, h.Team1Wins, h.Team2, h.Team2Wins, h.Draws, h.Total, formatMatches(h.Matches))
		}
		fallthrough
	case strings.Contains(nq, "matches") && len(teams) >= 1:
		ms := s.SearchMatches(MatchFilter{Team: teams[0], Competition: comp, Season: year, Limit: 20})
		return fmt.Sprintf("Matches for %s (%s %d, %d shown):\n%s", teams[0], orEmpty(comp, "all competitions"), year, len(ms), formatMatches(ms))
	case strings.Contains(nq, "who is") || strings.Contains(nq, "who's"):
		name := strings.TrimSpace(strings.TrimPrefix(strings.ToLower(q), "who is "))
		name = strings.TrimPrefix(name, "who's ")
		if ps := s.SearchPlayers(PlayerFilter{Name: name, Limit: 5}); len(ps) > 0 {
			return formatPlayers(ps)
		}
		return fmt.Sprintf("No player named %q found in the FIFA dataset.", name)
	case strings.Contains(nq, "highest-rated") || strings.Contains(nq, "top") && strings.Contains(nq, "player") || strings.Contains(nq, "top brazilian") || strings.Contains(nq, "top-rated"):
		if len(teams) >= 1 {
			return fmt.Sprintf("Top-rated players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerFilter{Club: teams[0], Limit: 10})))
		}
		return "Top Brazilian players:\n" + formatPlayers(s.SearchPlayers(PlayerFilter{BrazilianOnly: true, Limit: 10}))
	case strings.Contains(nq, "brazilian players"):
		if len(teams) >= 1 {
			return fmt.Sprintf("Brazilian players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerFilter{Club: teams[0], Nationality: "Brazil", Limit: 20})))
		}
		return "Top Brazilian players:\n" + formatPlayers(s.SearchPlayers(PlayerFilter{BrazilianOnly: true, Limit: 20}))
	case strings.Contains(nq, "players") && len(teams) >= 1:
		pos := ""
		for _, p := range []string{"forward", "forwards", "st", "gk", "goalkeeper", "defender"} {
			if strings.Contains(nq, p) {
				pos = p
				break
			}
		}
		_ = pos
		return fmt.Sprintf("Players at %s:\n%s", teams[0], formatPlayers(s.SearchPlayers(PlayerFilter{Club: teams[0], Limit: 20})))
	case strings.Contains(nq, "competitions") && len(teams) >= 1:
		comps := s.TeamCompetitions(teams[0])
		var parts []string
		for k, v := range comps {
			parts = append(parts, fmt.Sprintf("%s (%d matches)", k, v))
		}
		sort.Strings(parts)
		return fmt.Sprintf("%s has played in: %s", teams[0], strings.Join(parts, ", "))
	case strings.Contains(nq, "home record") && len(teams) >= 1:
		return formatTeamStats(s.TeamStats(teams[0], year, comp, true, false))
	case len(teams) >= 1:
		return fmt.Sprintf("Matches for %s:\n%s", teams[0], formatMatches(s.SearchMatches(MatchFilter{Team: teams[0], Competition: comp, Season: year, Limit: 20})))
	}
	return fmt.Sprintf("I could not parse that question. Try asking about matches between two teams, a team's record in a season, standings, the biggest wins, average goals, or players by name/club/nationality. Example: \"What matches did Palmeiras play in 2023?\"")
}

func (s *Store) bestAwayRecord(minMatches int, competition string, season int) (TeamStats, bool) {
	best := TeamStats{}
	found := false
	seen := map[string]bool{}
	for _, m := range s.Matches {
		for _, k := range []string{m.HomeKey(), m.AwayKey()} {
			if seen[k] {
				continue
			}
			seen[k] = true
			st := s.TeamStats(k, season, competition, false, true)
			if st.Matches < minMatches {
				continue
			}
			if !found || st.WinRate > best.WinRate || (st.WinRate == best.WinRate && st.Wins > best.Wins) {
				best, found = st, true
			}
		}
	}
	return best, found
}
