package query

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/normalize"
	"fmt"
	"sort"
	"strings"
)

// TeamStatsResult is the outcome of a team statistics query.
type TeamStatsResult struct {
	TeamKey     string
	Team        string // display name
	Scope       string // all | home | away
	Competition string // display name or "" when all competitions
	Season      int    // 0 = all seasons
	Record      Record
	HomeRecord  Record // meaningful when Scope == "all"
	AwayRecord  Record
	Breakdown   []CompRecord // per-competition split (filter applied except competition)
	RecentForm  string       // last 5 results, most recent first, e.g. "W-D-L-W-W"
	Note        string
}

// CompRecord is one row of the per-competition breakdown.
type CompRecord struct {
	Competition string
	Record      Record
}

// Text renders the team statistics answer in the specification's style.
func (r TeamStatsResult) Text() string {
	var b strings.Builder
	scopeLabel := map[string]string{"all": "overall", "home": "home", "away": "away"}[r.Scope]
	fmt.Fprintf(&b, "%s — %s record", r.Team, scopeLabel)
	if r.Competition != "" {
		fmt.Fprintf(&b, " (%s", r.Competition)
		if r.Season > 0 {
			fmt.Fprintf(&b, ", %d", r.Season)
		}
		b.WriteString(")")
	} else if r.Season > 0 {
		fmt.Fprintf(&b, " (season %d)", r.Season)
	}
	b.WriteString(":\n")
	fmt.Fprintf(&b, "- Matches: %d\n", r.Record.Matches)
	fmt.Fprintf(&b, "- Wins: %d, Draws: %d, Losses: %d\n", r.Record.Wins, r.Record.Draws, r.Record.Losses)
	fmt.Fprintf(&b, "- Goals For: %d, Goals Against: %d\n", r.Record.GoalsFor, r.Record.GoalsAgainst)
	fmt.Fprintf(&b, "- Win rate: %.1f%%\n", r.Record.WinRate())
	if r.Scope == "all" && (r.HomeRecord.Matches > 0 || r.AwayRecord.Matches > 0) {
		fmt.Fprintf(&b, "- Home: %s\n", r.HomeRecord.format())
		fmt.Fprintf(&b, "- Away: %s\n", r.AwayRecord.format())
	}
	if len(r.Breakdown) > 0 {
		b.WriteString("- By competition:\n")
		for _, cb := range r.Breakdown {
			fmt.Fprintf(&b, "  - %s: %s\n", cb.Competition, cb.Record.format())
		}
	}
	if r.RecentForm != "" {
		fmt.Fprintf(&b, "- Recent form (last %d): %s\n", strings.Count(r.RecentForm, "-")+1, r.RecentForm)
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", r.Note)
	}
	return b.String()
}

// TeamStats computes win/draw/loss records, goals and per-competition
// breakdowns for one team, optionally narrowed to a competition, season and
// home/away scope.
func (e *Engine) TeamStats(team, competition string, season int, scope string) (TeamStatsResult, error) {
	var res TeamStatsResult
	key, display, err := e.ResolveTeam(team)
	if err != nil {
		return res, err
	}
	res.TeamKey, res.Team = key, display
	res.Scope = strings.ToLower(strings.TrimSpace(scope))
	if res.Scope == "" {
		res.Scope = "all"
	}
	if res.Scope != "all" && res.Scope != "home" && res.Scope != "away" {
		return res, fmt.Errorf("invalid scope %q (use all, home or away)", scope)
	}
	compID := ""
	if strings.TrimSpace(competition) != "" {
		id, err := e.ResolveCompetition(competition)
		if err != nil {
			return res, err
		}
		compID = id
	}
	res.Competition = dataset.CompetitionDisplay[compID]
	res.Season = season

	var matches []dataset.Match
	for _, id := range e.G.MatchesOf(key) {
		m := e.DS.Matches[id]
		if compID != "" && m.Competition != compID {
			continue
		}
		if season > 0 && m.Season != season {
			continue
		}
		matches = append(matches, m)
	}

	// Scope filter for the headline record.
	var scoped []dataset.Match
	for _, m := range matches {
		switch res.Scope {
		case "home":
			if m.HomeKey != key {
				continue
			}
		case "away":
			if m.AwayKey != key {
				continue
			}
		}
		scoped = append(scoped, m)
	}
	for _, m := range scoped {
		res.Record.add(key, m)
	}
	if res.Scope == "all" {
		for _, m := range matches {
			if m.HomeKey == key {
				res.HomeRecord.add(key, m)
			} else {
				res.AwayRecord.add(key, m)
			}
		}
	}

	// Per-competition breakdown (ignores the competition filter, keeps season).
	byComp := map[string]*Record{}
	var compOrder []string
	for _, m := range matches {
		r, ok := byComp[m.Competition]
		if !ok {
			r = &Record{}
			byComp[m.Competition] = r
			compOrder = append(compOrder, m.Competition)
		}
		r.add(key, m)
	}
	sort.Strings(compOrder)
	for _, c := range compOrder {
		res.Breakdown = append(res.Breakdown, CompRecord{
			Competition: dataset.CompetitionDisplay[c],
			Record:      *byComp[c],
		})
	}

	// Recent form: last 5 scoped matches by date, most recent first.
	sorted := append([]dataset.Match(nil), scoped...)
	sort.SliceStable(sorted, func(i, j int) bool {
		di, dj := sorted[i].Date, sorted[j].Date
		if di.IsZero() {
			return false
		}
		if dj.IsZero() {
			return true
		}
		return di.After(dj)
	})
	if len(sorted) > 5 {
		sorted = sorted[:5]
	}
	var form []string
	for _, m := range sorted {
		switch m.Result() {
		case "H":
			if m.HomeKey == key {
				form = append(form, "W")
			} else {
				form = append(form, "L")
			}
		case "A":
			if m.AwayKey == key {
				form = append(form, "W")
			} else {
				form = append(form, "L")
			}
		default:
			form = append(form, "D")
		}
	}
	res.RecentForm = strings.Join(form, "-")

	if res.Record.Matches == 0 {
		res.Note = "no matches found for this team with the given filters"
	}
	return res, nil
}

// StandingsRow is one row of a calculated league table.
type StandingsRow struct {
	Pos          int
	TeamKey      string
	Team         string
	Played       int
	Wins         int
	Draws        int
	Losses       int
	GoalsFor     int
	GoalsAgainst int
	GoalDiff     int
	Points       int
}

// KnockoutInfo summarizes one round/stage of a cup competition.
type KnockoutInfo struct {
	Label   string
	Matches int
	Lines   []string
}

// StandingsResult is the outcome of a standings query.
type StandingsResult struct {
	Competition  string
	Display      string
	Season       int
	Format       string // "league" or "knockout"
	Sources      []string
	Matches      int
	Rows         []StandingsRow
	Champion     string
	ChampionNote string
	Knockout     []KnockoutInfo
	Note         string
}

// Text renders the standings answer in the specification's style.
func (r StandingsResult) Text() string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s — %d %s standings", r.Display, r.Season, map[string]string{"league": "final", "knockout": ""}[r.Format])
	if r.Format == "knockout" {
		b.WriteString(" summary")
	}
	fmt.Fprintf(&b, " (calculated from %d matches", r.Matches)
	if len(r.Sources) > 0 {
		fmt.Fprintf(&b, "; sources: %s", strings.Join(r.Sources, ", "))
	}
	b.WriteString(")\n")

	if r.Format == "league" {
		b.WriteString(fmt.Sprintf("%-4s %-28s %4s %4s %4s %4s %5s %5s %5s %5s\n",
			"#", "Team", "P", "W", "D", "L", "GF", "GA", "GD", "PTS"))
		for _, row := range r.Rows {
			fmt.Fprintf(&b, "%-4d %-28s %4d %4d %4d %4d %5d %5d %5d %5d\n",
				row.Pos, row.Team, row.Played, row.Wins, row.Draws, row.Losses,
				row.GoalsFor, row.GoalsAgainst, row.GoalDiff, row.Points)
		}
		if r.Champion != "" {
			fmt.Fprintf(&b, "\nChampion (top of table): %s\n", r.Champion)
		}
		b.WriteString("Note: the dataset does not mark promotion/relegation; the bottom of the table is shown for reference.\n")
	} else {
		for _, k := range r.Knockout {
			fmt.Fprintf(&b, "%s: %d matches\n", k.Label, k.Matches)
			for _, l := range k.Lines {
				b.WriteString("  " + l + "\n")
			}
		}
		if r.Champion != "" {
			fmt.Fprintf(&b, "\nChampion: %s\n", r.Champion)
		}
		if r.ChampionNote != "" {
			fmt.Fprintf(&b, "Note: %s\n", r.ChampionNote)
		}
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", r.Note)
	}
	return strings.TrimRight(b.String(), "\n")
}

// Standings calculates the league table for a league competition, or a
// round-by-round summary (including the final) for knockout competitions.
// When two source files record the same competition+season the deduplicated
// union is used; an optional source filter restricts to one file.
func (e *Engine) Standings(competition string, season int, source string) (StandingsResult, error) {
	var res StandingsResult
	compID, err := e.ResolveCompetition(competition)
	if err != nil {
		return res, err
	}
	if compID == "" {
		return res, fmt.Errorf("competition is required for standings")
	}
	if season <= 0 {
		return res, fmt.Errorf("season is required for standings (e.g. season=2019)")
	}
	res.Competition = compID
	res.Display = dataset.CompetitionDisplay[compID]
	res.Season = season
	res.Format = "league"
	if !dataset.IsLeagueFormat(compID) {
		res.Format = "knockout"
	}

	sourceFilter := normalize.FoldQuery(source)
	var matches []dataset.Match
	for _, id := range e.DS.ByCompetitionSeason[dataset.SeasonKey(compID, season)] {
		m := e.DS.Matches[id]
		if sourceFilter != "" {
			matched := normalize.FoldQuery(m.Source) == sourceFilter
			for _, alt := range m.AlsoIn {
				if normalize.FoldQuery(alt) == sourceFilter {
					matched = true
				}
			}
			if !matched {
				continue
			}
		}
		matches = append(matches, m)
		res.Sources = appendUnique(res.Sources, m.Source)
		// Provenance: a deduplicated fixture was recorded in every listed
		// source, so all of them contributed to the calculation.
		for _, alt := range m.AlsoIn {
			res.Sources = appendUnique(res.Sources, alt)
		}
	}
	res.Matches = len(matches)
	if len(matches) == 0 {
		return res, fmt.Errorf("no %s matches found for season %d", res.Display, season)
	}

	if res.Format == "league" {
		byTeam := map[string]*StandingsRow{}
		for _, m := range matches {
			for _, key := range []string{m.HomeKey, m.AwayKey} {
				if _, ok := byTeam[key]; !ok {
					byTeam[key] = &StandingsRow{TeamKey: key, Team: normalize.DisplayFor(key)}
				}
			}
			hg, ag := m.HomeGoals, m.AwayGoals
			tallyRow(byTeam[m.HomeKey], hg > ag, hg == ag, hg < ag, hg, ag)
			tallyRow(byTeam[m.AwayKey], ag > hg, ag == hg, ag < hg, ag, hg)
		}
		for _, row := range byTeam {
			row.Played = row.Wins + row.Draws + row.Losses
			row.GoalDiff = row.GoalsFor - row.GoalsAgainst
			row.Points = row.Wins*3 + row.Draws
			res.Rows = append(res.Rows, *row)
		}
		sort.Slice(res.Rows, func(i, j int) bool {
			ri, rj := res.Rows[i], res.Rows[j]
			if ri.Points != rj.Points {
				return ri.Points > rj.Points
			}
			if ri.Wins != rj.Wins {
				return ri.Wins > rj.Wins
			}
			if ri.GoalDiff != rj.GoalDiff {
				return ri.GoalDiff > rj.GoalDiff
			}
			if ri.GoalsFor != rj.GoalsFor {
				return ri.GoalsFor > rj.GoalsFor
			}
			return ri.Team < rj.Team
		})
		for i := range res.Rows {
			res.Rows[i].Pos = i + 1
		}
		if len(res.Rows) > 0 {
			top := res.Rows[0]
			res.Champion = fmt.Sprintf("%s (%d pts, %dW %dD %dL)", top.Team, top.Points, top.Wins, top.Draws, top.Losses)
			res.ChampionNote = "computed from match results; the datasets do not carry official title metadata"
		}
		return res, nil
	}

	// Knockout format: group by round (cup) or stage (Libertadores).
	groups := map[string][]dataset.Match{}
	var order []string
	labelFor := func(m dataset.Match) string {
		if compID == dataset.CompCopaBrasil {
			if m.Round == "" {
				return "unspecified round"
			}
			if m.Round == "8" {
				return "Final" // Copa do Brasil round 8 is the two-legged final
			}
			return "Round " + m.Round
		}
		if m.Stage == "" {
			return "unspecified stage"
		}
		return titleCase(m.Stage)
	}
	for _, m := range matches {
		label := labelFor(m)
		if _, ok := groups[label]; !ok {
			order = append(order, label)
		}
		groups[label] = append(groups[label], m)
	}
	// Order rounds numerically when possible; stages in canonical order.
	stageOrder := []string{"Group stage", "Round of 16", "Quarterfinals", "Semifinals", "Final"}
	sort.SliceStable(order, func(i, j int) bool {
		ri, rj := roundNum(order[i]), roundNum(order[j])
		if ri > 0 && rj > 0 {
			return ri < rj
		}
		if ri > 0 && rj == 0 {
			return true
		}
		if ri == 0 && rj > 0 {
			return false
		}
		return stageIndex(order[i], stageOrder) < stageIndex(order[j], stageOrder)
	})
	for _, label := range order {
		ki := KnockoutInfo{Label: label}
		for _, m := range groups[label] {
			ki.Matches++
			ki.Lines = append(ki.Lines, formatMatchLine(NewMatchView(m)))
		}
		res.Knockout = append(res.Knockout, ki)
	}
	// Final aggregate for two-legged finals.
	if legs, ok := groups["Final"]; ok && len(legs) > 0 {
		champ, note := e.aggregateFinal(legs)
		res.Champion = champ
		res.ChampionNote = note
	} else {
		res.ChampionNote = "no final matches recorded for this season in the dataset"
	}
	return res, nil
}

// titleCase upper-cases the first letter of each word, leaving the rest
// lower-case (used for stage labels like "group stage" -> "Group Stage").
func titleCase(s string) string {
	words := strings.Fields(strings.ToLower(s))
	for i, w := range words {
		if w == "" {
			continue
		}
		r := []rune(w)
		words[i] = strings.ToUpper(string(r[0])) + string(r[1:])
	}
	return strings.Join(words, " ")
}

func tallyRow(row *StandingsRow, win, draw, loss bool, gf, ga int) {
	row.Played++
	row.GoalsFor += gf
	row.GoalsAgainst += ga
	switch {
	case win:
		row.Wins++
	case draw:
		row.Draws++
	case loss:
		row.Losses++
	}
}

// aggregateFinal computes the winner of a two-legged final from the legs'
// scores. The datasets carry no extra-time/penalty metadata, so level
// aggregates are reported as undeterminable.
func (e *Engine) aggregateFinal(legs []dataset.Match) (champion, note string) {
	if len(legs) == 0 {
		return "", ""
	}
	// Group legs by unordered team pair.
	type pairKey struct{ a, b string }
	pairs := map[pairKey][]dataset.Match{}
	for _, m := range legs {
		k := pairKey{m.HomeKey, m.AwayKey}
		rev := pairKey{m.AwayKey, m.HomeKey}
		if _, ok := pairs[k]; !ok {
			if _, ok2 := pairs[rev]; ok2 {
				k = rev
			}
		}
		pairs[k] = append(pairs[k], m)
	}
	if len(pairs) > 1 {
		return "", "multiple final pairings recorded; champion not determinable"
	}
	for _, ms := range pairs {
		var totals = map[string]int{}
		for _, m := range ms {
			totals[m.HomeKey] += m.HomeGoals
			totals[m.AwayKey] += m.AwayGoals
		}
		if len(totals) != 2 {
			return "", "final legs incomplete; champion not determinable"
		}
		var teams []string
		for t := range totals {
			teams = append(teams, t)
		}
		sort.Strings(teams)
		t1, t2 := teams[0], teams[1]
		s1, s2 := totals[t1], totals[t2]
		if s1 == s2 {
			return "", fmt.Sprintf("final tied on aggregate (%d-%d) across %d legs; the datasets carry no extra-time or penalty data, so the champion is not determinable", s1, s2, len(ms))
		}
		winner, loser := t1, t2
		ws, ls := s1, s2
		if s2 > s1 {
			winner, loser = t2, t1
			ws, ls = s2, s1
		}
		return fmt.Sprintf("%s (beat %s %d-%d on aggregate over %d legs)",
				normalize.DisplayFor(winner), normalize.DisplayFor(loser), ws, ls, len(ms)),
			"computed from final-leg scores; the datasets carry no official title metadata"
	}
	return "", ""
}

func roundNum(label string) int {
	var n int
	if _, err := fmt.Sscanf(label, "Round %d", &n); err == nil {
		return n
	}
	if strings.EqualFold(label, "Final") {
		return 99
	}
	return 0
}

func stageIndex(label string, order []string) int {
	for i, o := range order {
		if strings.EqualFold(o, label) {
			return i
		}
	}
	return len(order)
}

func appendUnique(ss []string, s string) []string {
	for _, x := range ss {
		if x == s {
			return ss
		}
	}
	return append(ss, s)
}

// TeamRanking is one row of list_teams output.
type TeamRanking struct {
	Key       string
	Team      string
	Matches   int
	FirstSeen string
	LastSeen  string
}

// ListTeamsResult is the outcome of a team listing query.
type ListTeamsResult struct {
	Competition string
	Total       int
	Teams       []TeamRanking
}

// Text renders the team listing.
func (r ListTeamsResult) Text() string {
	var b strings.Builder
	if r.Competition != "" {
		fmt.Fprintf(&b, "Teams in %s (%d total, showing %d):\n", r.Competition, r.Total, len(r.Teams))
	} else {
		fmt.Fprintf(&b, "All teams in dataset (%d total, showing %d):\n", r.Total, len(r.Teams))
	}
	for i, t := range r.Teams {
		fmt.Fprintf(&b, "%2d. %-28s %5d matches (%s – %s)\n", i+1, t.Team, t.Matches, t.FirstSeen, t.LastSeen)
	}
	return b.String()
}

// ListTeams lists canonical teams ranked by matches played, optionally
// restricted to one competition.
func (e *Engine) ListTeams(competition string, limit int) (ListTeamsResult, error) {
	var res ListTeamsResult
	compID := ""
	if strings.TrimSpace(competition) != "" {
		id, err := e.ResolveCompetition(competition)
		if err != nil {
			return res, err
		}
		compID = id
		res.Competition = dataset.CompetitionDisplay[compID]
	}
	type entry struct {
		key string
		n   int
	}
	var entries []entry
	for key, t := range e.DS.Teams {
		if compID != "" && t.Competitions[compID] == 0 {
			continue
		}
		entries = append(entries, entry{key, t.Matches})
		if compID != "" {
			entries[len(entries)-1].n = t.Competitions[compID]
		}
	}
	sort.Slice(entries, func(i, j int) bool {
		if entries[i].n != entries[j].n {
			return entries[i].n > entries[j].n
		}
		return entries[i].key < entries[j].key
	})
	res.Total = len(entries)
	if limit <= 0 {
		limit = 50
	}
	if limit > 500 {
		limit = 500
	}
	if len(entries) > limit {
		entries = entries[:limit]
	}
	for _, en := range entries {
		t := e.DS.Teams[en.key]
		row := TeamRanking{Key: en.key, Team: t.Display, Matches: en.n}
		if !t.FirstSeen.IsZero() {
			row.FirstSeen = t.FirstSeen.Format("2006-01-02")
		} else {
			row.FirstSeen = "?"
		}
		if !t.LastSeen.IsZero() {
			row.LastSeen = t.LastSeen.Format("2006-01-02")
		} else {
			row.LastSeen = "?"
		}
		res.Teams = append(res.Teams, row)
	}
	return res, nil
}

// CompetitionListing is one row of list_competitions output.
type CompetitionListing struct {
	ID        string
	Display   string
	Sources   []string
	Seasons   []int
	Matches   int
	Format    string
	FirstDate string
	LastDate  string
}

// ListCompetitionsResult is the outcome of the competition listing.
type ListCompetitionsResult struct {
	Competitions []CompetitionListing
}

// Text renders the competition listing.
func (r ListCompetitionsResult) Text() string {
	var b strings.Builder
	fmt.Fprintf(&b, "Competitions in dataset (%d):\n", len(r.Competitions))
	for _, c := range r.Competitions {
		seasons := "n/a"
		if len(c.Seasons) > 0 {
			seasons = fmt.Sprintf("%d-%d", c.Seasons[0], c.Seasons[len(c.Seasons)-1])
		}
		dates := ""
		if c.FirstDate != "" && c.LastDate != "" {
			dates = fmt.Sprintf(" (%s to %s)", c.FirstDate, c.LastDate)
		}
		fmt.Fprintf(&b, "- %s [%s]: %d matches, seasons %s%s\n  sources: %s; format: %s\n",
			c.Display, c.ID, c.Matches, seasons, dates,
			strings.Join(c.Sources, ", "), c.Format)
	}
	b.WriteString("\nNote: 'Brasileirão Série A' merges the two dedicated Serie A files (deduplicated);\nthe extended dataset's own 'Série A/B/C' labels are kept as separate competitions.")
	return b.String()
}

// ListCompetitions summarizes every competition: sources, seasons, size, format.
func (e *Engine) ListCompetitions() ListCompetitionsResult {
	var res ListCompetitionsResult
	ids := make([]string, 0, len(e.DS.Competitions))
	for id := range e.DS.Competitions {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	for _, id := range ids {
		c := e.DS.Competitions[id]
		listing := CompetitionListing{
			ID:      c.ID,
			Display: c.Display,
			Sources: c.Sources,
			Seasons: c.Seasons,
			Matches: c.Matches,
			Format:  "league",
		}
		if !c.IsLeague {
			listing.Format = "knockout (cup)"
		}
		if !c.FirstDate.IsZero() {
			listing.FirstDate = c.FirstDate.Format("2006-01-02")
		}
		if !c.LastDate.IsZero() {
			listing.LastDate = c.LastDate.Format("2006-01-02")
		}
		res.Competitions = append(res.Competitions, listing)
	}
	return res
}
