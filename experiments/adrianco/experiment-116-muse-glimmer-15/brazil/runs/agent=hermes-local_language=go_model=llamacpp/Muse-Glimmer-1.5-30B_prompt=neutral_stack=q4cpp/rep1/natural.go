package main

import (
	"fmt"
	"regexp"
	"sort"
	"strings"
)

// AnswerQuestion is a heuristic natural-language front end over the typed
// query methods. It resolves team names against the loaded data (longest
// first, accent-insensitive), extracts a year and a competition, and routes
// to the relevant query. It is intentionally transparent: when it cannot
// route a question it says so and lists what it understood, rather than
// inventing an answer.
func (s *Store) AnswerQuestion(q string) string {
	lower := strings.ToLower(q)
	norm := NormalizeString(q)
	year, _ := FindYear(q)
	comp := detectCompetition(norm)
	teams := s.detectTeams(norm)

	// --- Competition / season analytics ---
	if containsAny(lower, "average goals", "goals per match") {
		return FormatCompetitionStats(s.CompetitionStats(competitionOr(comp, "Brasileirão"), year))
	}
	if containsAny(lower, "biggest win", "biggest victories", "largest win", "biggest margin") {
		return FormatBiggestWins(s.BiggestWins(competitionOr(comp, "Brasileirão"), 10), competitionOr(comp, "Brasileirão"))
	}
	if containsAny(lower, "best home record", "best home", "home record") && len(teams) == 0 {
		return FormatBestRecord(s.BestRecord(competitionOr(comp, "Brasileirão"), year, false, 10, 5), false)
	}
	if containsAny(lower, "best away record", "best away") {
		return FormatBestRecord(s.BestRecord(competitionOr(comp, "Brasileirão"), year, true, 10, 5), true)
	}
	if containsAny(lower, "scored the most", "most goals", "top scorers", "top scoring") && len(teams) == 0 {
		c := competitionOr(comp, "Brasileirão")
		var b strings.Builder
		fmt.Fprintf(&b, "Top scoring teams in %s %d:\n", CanonicalCompetition(c), year)
		for i, t := range s.TopScoringTeams(c, year, 10) {
			fmt.Fprintf(&b, "%d. %s - %d goals in %d matches (%.2f/match)\n", i+1, t.Team, t.GoalsFor, t.Played, t.GoalsPerMatch)
		}
		return b.String()
	}
	if containsAny(lower, "standings", "who won", "champion", "final table") {
		c := competitionOr(comp, "Brasileirão")
		if year == 0 {
			return fmt.Sprintf("Please specify a season, e.g. 'Who won the 2019 Brasileirão?'. Competition understood: %s.", CanonicalCompetition(c))
		}
		return FormatStandings(s.Standings(c, year), c, year)
	}
	if containsAny(lower, "compare") && countYears(q) >= 2 {
		years := allYears(q)
		var b strings.Builder
		c := competitionOr(comp, "Brasileirão")
		for _, y := range years {
			b.WriteString(FormatCompetitionStats(s.CompetitionStats(c, y)))
			b.WriteString("\n")
		}
		return b.String()
	}

	// --- Derbies ---
	if strings.Contains(lower, "derby") || strings.Contains(lower, "derbies") || strings.Contains(lower, "derbi") {
		return FormatMatches(s.Derbies(year, comp), fmt.Sprintf("Derbies in %d:", year))
	}

	// --- Two-team questions ---
	if len(teams) >= 2 {
		a, b := teams[0], teams[1]
		if containsAny(lower, "last play", "last played", "most recent") {
			ms := s.SearchMatches(MatchQuery{Team: a, Opponent: b, Limit: 10000})
			if len(ms) == 0 {
				return fmt.Sprintf("No matches between %s and %s in the dataset.", a, b)
			}
			latest := ms[len(ms)-1]
			return fmt.Sprintf("Most recent match: %s.\nHead-to-head: %s", FormatMatch(latest), FormatHeadToHead(s.HeadToHead(a, b)))
		}
		if containsAny(lower, "score") && containsAny(lower, "last", "most recent") {
			ms := s.SearchMatches(MatchQuery{Team: a, Opponent: b, Limit: 10000})
			if len(ms) == 0 {
				return fmt.Sprintf("No matches between %s and %s in the dataset.", a, b)
			}
			return fmt.Sprintf("Latest score: %s.", FormatMatch(ms[len(ms)-1]))
		}
		h := s.HeadToHead(a, b)
		return FormatHeadToHead(h)
	}

	// --- Player questions (no team matched) ---
	if containsAny(lower, "who is", "who are", "find", "player", "players") && len(teams) == 0 {
		if ps := s.findPlayerByName(extractNameCandidate(q)); len(ps) > 0 && extractNameCandidate(q) != "" && !containsAny(lower, "brazilian", "highest", "top") {
			return FormatPlayers(ps, "")
		}
		if containsAny(lower, "brazilian", "brazil") {
			return FormatPlayers(s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 10}), "Top-rated Brazilian players in dataset:")
		}
		if containsAny(lower, "forwards", "forward") {
			if club := s.detectClubFor(q); club != "" {
				return FormatPlayers(s.SearchPlayers(PlayerQuery{Club: club, Position: "forward", Limit: 10}), "Forwards at "+club+":")
			}
		}
		// Club-only player lookup falls through to team handling below when a
		// club name is present.
		if club := s.detectClubFor(q); club != "" {
			heading := "Players at " + club + ":"
			if containsAny(lower, "highest", "top", "rated", "best") {
				heading = "Top-rated players at " + club + ":"
			}
			return FormatPlayers(s.SearchPlayers(PlayerQuery{Club: club, Limit: 10}), heading)
		}
		if containsAny(lower, "brazilian", "brazil") {
			return FormatPlayers(s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 10}), "Top-rated Brazilian players in dataset:")
		}
	}

	// --- Single-team questions ---
	if len(teams) == 1 {
		team := teams[0]
		if containsAny(lower, "competitions has", "competitions did", "which competitions", "played in") && !containsAny(lower, "matches did", "home record") {
			return fmt.Sprintf("%s has played in: %s", team, strings.Join(s.CompetitionsFor(team), ", "))
		}
		if containsAny(lower, "home record") {
			return FormatTeamStats(s.TeamStats(team, year, comp, true, false))
		}
		if containsAny(lower, "away record") {
			return FormatTeamStats(s.TeamStats(team, year, comp, false, true))
		}
		if containsAny(lower, "forwards", "forward") {
			return FormatPlayers(s.SearchPlayers(PlayerQuery{Club: team, Position: "forward", Limit: 10}), "Forwards at "+team+":")
		}
		if containsAny(lower, "players") {
			return FormatPlayers(s.SearchPlayers(PlayerQuery{Club: team, Limit: 10}), "Players at "+team+":")
		}
		if containsAny(lower, "matches", "play", "played") {
			ms := s.SearchMatches(MatchQuery{Team: team, Competition: comp, Season: year, Limit: 20})
			return FormatMatches(ms, fmt.Sprintf("Matches involving %s:", team))
		}
		// Bare team name: statistics plus recent matches.
		var b strings.Builder
		b.WriteString(FormatTeamStats(s.TeamStats(team, year, comp, false, false)))
		b.WriteString("\n")
		b.WriteString(FormatMatches(s.SearchMatches(MatchQuery{Team: team, Competition: comp, Season: year, Limit: 5}), "Recent matches:"))
		return b.String()
	}

	// --- Player-name fallback (capitalized name, no keywords) ---
	if name := extractNameCandidate(q); name != "" {
		if ps := s.findPlayerByName(name); len(ps) > 0 {
			return FormatPlayers(ps, "")
		}
	}

	return fmt.Sprintf("I could not answer that from the loaded data. Understood: year=%v, competition=%s, teams=%v. Try e.g. 'Flamengo vs Fluminense', 'Who won the 2019 Brasileirão?', 'Top Brazilian players', or 'Average goals per match in the Brasileirão'.", year, CanonicalCompetition(comp), teams)
}

func competitionOr(c string, fallback string) string {
	if c == "" {
		return fallback
	}
	return c
}

func containsAny(s string, subs ...string) bool {
	for _, sub := range subs {
		if strings.Contains(s, sub) {
			return true
		}
	}
	return false
}

func countYears(q string) int { return len(allYears(q)) }

func allYears(q string) []int {
	matches := regexp.MustCompile(`\b(19|20)\d\d\b`).FindAllString(q, -1)
	var out []int
	seen := map[int]bool{}
	for _, m := range matches {
		var y int
		fmt.Sscanf(m, "%d", &y)
		if !seen[y] {
			seen[y] = true
			out = append(out, y)
		}
	}
	sort.Ints(out)
	return out
}

func detectCompetition(norm string) string {
	switch {
	case strings.Contains(norm, "libertadores"):
		return "Copa Libertadores"
	case strings.Contains(norm, "copa do brasil"), strings.Contains(norm, "brazilian cup"):
		return "Copa do Brasil"
	case strings.Contains(norm, "serie b"):
		return "Serie B"
	case strings.Contains(norm, "serie c"):
		return "Serie C"
	case strings.Contains(norm, "serie a"), strings.Contains(norm, "brasileirao"), strings.Contains(norm, "campeonato brasileiro"):
		return "Brasileirão"
	}
	return ""
}

// detectTeams finds known team names (from the loaded data, longest first)
// mentioned in a normalized question.
func (s *Store) detectTeams(norm string) []string {
	byKey := map[string]string{}
	for _, m := range s.Matches {
		byKey[m.HomeKey] = m.HomeTeam
		byKey[m.AwayKey] = m.AwayTeam
	}
	keys := make([]string, 0, len(byKey))
	for k := range byKey {
		keys = append(keys, k)
	}
	sort.Slice(keys, func(i, j int) bool { return len(keys[i]) > len(keys[j]) })
	var found []string
	used := map[string]bool{}
	for _, k := range keys {
		if used[k] {
			continue
		}
		// Word-boundary-ish containment: require spaces or string edges.
		idx := strings.Index(norm, k)
		for idx >= 0 {
			beforeOK := idx == 0 || norm[idx-1] == ' '
			end := idx + len(k)
			afterOK := end == len(norm) || norm[end] == ' '
			if beforeOK && afterOK {
				found = append(found, byKey[k])
				used[k] = true
				break
			}
			next := strings.Index(norm[idx+1:], k)
			if next < 0 {
				break
			}
			idx = idx + 1 + next
		}
	}
	// Preserve order of appearance in the question.
	sort.SliceStable(found, func(i, j int) bool {
		return strings.Index(norm, NormalizeString(found[i])) < strings.Index(norm, NormalizeString(found[j]))
	})
	return found
}

// detectClubFor finds a FIFA club name mentioned in the question
// (accent-insensitive, longest match first).
func (s *Store) detectClubFor(q string) string {
	norm := NormalizeString(q)
	seen := map[string]bool{}
	var clubs []string
	for _, p := range s.Players {
		if p.Club != "" && !seen[p.Club] {
			seen[p.Club] = true
			clubs = append(clubs, p.Club)
		}
	}
	sort.Slice(clubs, func(i, j int) bool { return len(clubs[i]) > len(clubs[j]) })
	for _, c := range clubs {
		if strings.Contains(norm, NormalizeString(c)) {
			return c
		}
	}
	return ""
}

// findPlayerByName tries the full name, then the surname, then the first
// name, so "Gabriel Barbosa" finds Gabriel Jesus when no exact match exists.
func (s *Store) findPlayerByName(name string) []Player {
	if name == "" {
		return nil
	}
	if ps := s.SearchPlayers(PlayerQuery{Name: name, Limit: 10}); len(ps) > 0 {
		return ps
	}
	parts := strings.Fields(name)
	if len(parts) > 1 {
		if ps := s.SearchPlayers(PlayerQuery{Name: parts[len(parts)-1], Limit: 10}); len(ps) > 0 {
			return ps
		}
		if ps := s.SearchPlayers(PlayerQuery{Name: parts[0], Limit: 10}); len(ps) > 0 {
			return ps
		}
	}
	return nil
}

// extractNameCandidate returns the longest run of capitalized words that is
// not a stopword / team / competition phrase, e.g. "Gabriel Barbosa".
func extractNameCandidate(q string) string {
	words := strings.FieldsFunc(q, func(r rune) bool { return r == ' ' || r == '?' || r == ',' })
	stop := map[string]bool{"Who": true, "What": true, "When": true, "Show": true, "Find": true, "Tell": true, "The": true, "And": true, "Is": true, "Are": true, "Did": true, "Does": true, "All": true, "Me": true}
	var cand []string
	for _, w := range words {
		w = strings.Trim(w, "?.!,")
		if len(w) > 1 && w[0] >= 'A' && w[0] <= 'Z' && !stop[w] {
			cand = append(cand, w)
		}
	}
	if len(cand) == 0 {
		return ""
	}
	// Prefer the longest trailing capitalized run.
	return strings.Join(cand, " ")
}
