package query

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"

	"brazilian-soccer-mcp/internal/store"
	"brazilian-soccer-mcp/internal/textutil"
)

// ---------------------------------------------------------------------------
// Competition resolution
// ---------------------------------------------------------------------------

// competitionAliases maps user-supplied competition names (accent-folded,
// lower case) to canonical IDs.
var competitionAliases = map[string]string{
	"brasileirao":           store.CompBrasileirao,
	"brasileicao":           store.CompBrasileirao,
	"serie a":               store.CompBrasileirao,
	"seria a":               store.CompBrasileirao,
	"campeonato brasileiro": store.CompBrasileirao,
	"campeonato brasil":     store.CompBrasileirao,
	"brasileirao serie a":   store.CompBrasileirao,
	"serie b":               store.CompSerieB,
	"seria b":               store.CompSerieB,
	"brasileirao serie b":   store.CompSerieB,
	"serie c":               store.CompSerieC,
	"seria c":               store.CompSerieC,
	"brasileirao serie c":   store.CompSerieC,
	"copa do brasil":        store.CompCopaDoBrasil,
	"copa do brazil":        store.CompCopaDoBrasil,
	"brazilian cup":         store.CompCopaDoBrasil,
	"cup":                   store.CompCopaDoBrasil,
	"libertadores":          store.CompLibertadores,
	"copa libertadores":     store.CompLibertadores,
	"copa liber":            store.CompLibertadores,
}

// ResolveCompetition maps a free-form competition name to a canonical ID.
func (e *Engine) ResolveCompetition(q string) (string, bool) {
	q = strings.TrimSpace(q)
	if q == "" {
		return "", false
	}
	folded := textutil.FoldAccents(q)
	// canonical IDs first (case-insensitive)
	for id := range store.CompetitionDisplay {
		if strings.EqualFold(id, q) {
			return id, true
		}
	}
	if id, ok := competitionAliases[folded]; ok {
		return id, true
	}
	// substring fallback
	for alias, id := range competitionAliases {
		if strings.Contains(folded, alias) || strings.Contains(alias, folded) {
			return id, true
		}
	}
	return "", false
}

// IsCup reports whether a competition is knockout-style (no league table).
func IsCup(comp string) bool {
	return comp == store.CompCopaDoBrasil || comp == store.CompLibertadores
}

// ---------------------------------------------------------------------------
// Match search
// ---------------------------------------------------------------------------

// SearchMatchesParams are the inputs of the search_matches tool.
type SearchMatchesParams struct {
	Team        string // matches involving this team (either side)
	HomeTeam    string // matches with this team at home
	AwayTeam    string // matches with this team away
	Competition string // free-form competition name
	Season      int    // 0 = any
	DateFrom    string // ISO date, inclusive
	DateTo      string // ISO date, inclusive
	Source      string // source file name substring
	Round       string // round/stage; "final" resolves to the deepest cup round
	Rivalry     string // restrict to matches of this derby
	Limit       int    // 0 = default 50
}

// SearchMatchesResult is the output of the search_matches tool.
type SearchMatchesResult struct {
	Query       string      `json:"query"`
	Total       int         `json:"total"`
	Shown       int         `json:"shown"`
	Limit       int         `json:"limit"`
	Matches     []MatchView `json:"matches"`
	HeadToHead  *H2HSummary `json:"head_to_head,omitempty"`
	Note        string      `json:"note,omitempty"`
	Suggestions []string    `json:"suggestions,omitempty"`
}

// SearchMatches finds matches by team(s), competition, season, date range,
// source file, round and rivalry.
func (e *Engine) SearchMatches(p SearchMatchesParams) SearchMatchesResult {
	res := SearchMatchesResult{Query: describeSearch(p), Limit: clampLimit(p.Limit, 50, 500)}

	f := MatchFilter{Source: p.Source}
	if p.Competition != "" {
		comp, ok := e.ResolveCompetition(p.Competition)
		if !ok {
			res.Note = fmt.Sprintf("Unknown competition %q. Available: %s.", p.Competition, e.competitionList())
			return res
		}
		f.Competition = comp
	}
	f.Season = p.Season
	if p.DateFrom != "" {
		t, ok := textutil.ParseDate(p.DateFrom)
		if !ok {
			res.Note = fmt.Sprintf("Could not parse date_from %q (use YYYY-MM-DD).", p.DateFrom)
			return res
		}
		f.HasDateFrom, f.DateFrom = true, t
	}
	if p.DateTo != "" {
		t, ok := textutil.ParseDate(p.DateTo)
		if !ok {
			res.Note = fmt.Sprintf("Could not parse date_to %q (use YYYY-MM-DD).", p.DateTo)
			return res
		}
		f.HasDateTo, f.DateTo = true, t
	}

	// Team constraints
	var candidates []int
	teamQueries := 0
	if p.Team != "" {
		tr := e.ResolveTeam(p.Team)
		if !tr.Found {
			res.Note = fmt.Sprintf("No matches found for team %q.", p.Team)
			res.Suggestions = tr.Suggestions
			return res
		}
		candidates = tr.MatchIDs
		teamQueries++
	}
	if p.HomeTeam != "" {
		tr := e.ResolveTeam(p.HomeTeam)
		if !tr.Found {
			res.Note = fmt.Sprintf("No matches found for home team %q.", p.HomeTeam)
			res.Suggestions = tr.Suggestions
			return res
		}
		f.HomeKeys = tr.Keys.Keys
		teamQueries++
		if candidates == nil {
			candidates = tr.MatchIDs
		} else {
			candidates = intersectIDs(candidates, tr.MatchIDs)
		}
	}
	if p.AwayTeam != "" {
		tr := e.ResolveTeam(p.AwayTeam)
		if !tr.Found {
			res.Note = fmt.Sprintf("No matches found for away team %q.", p.AwayTeam)
			res.Suggestions = tr.Suggestions
			return res
		}
		f.AwayKeys = tr.Keys.Keys
		teamQueries++
		if candidates == nil {
			candidates = tr.MatchIDs
		} else {
			candidates = intersectIDs(candidates, tr.MatchIDs)
		}
	}
	if p.Rivalry != "" {
		r, ok := e.ResolveRivalry(p.Rivalry)
		if !ok {
			res.Note = fmt.Sprintf("Unknown rivalry %q. Known: %s.", p.Rivalry, e.rivalryList())
			return res
		}
		f.PairA = textutil.NormalizeTeam(r.TeamA)
		f.PairB = textutil.NormalizeTeam(r.TeamB)
	}
	if p.Round != "" && strings.EqualFold(p.Round, "final") && f.Competition != "" && IsCup(f.Competition) {
		if round, ok := e.deepestRound(f.Competition, p.Season); ok {
			f.Round = strconv.Itoa(round)
			res.Note = fmt.Sprintf("Cup final phase = round %d (the deepest round in the data for %s).", round, displayCompetition(f.Competition))
		}
	} else if p.Round != "" {
		f.Round = p.Round
	}

	if candidates == nil {
		candidates = e.s.MatchesFor(f.Competition, 0, "")
	}
	filtered := e.applyFilter(candidates, f)
	e.sortMatchesDesc(filtered)

	res.Total = len(filtered)
	n := res.Limit
	if n > len(filtered) {
		n = len(filtered)
	}
	for _, id := range filtered[:n] {
		res.Matches = append(res.Matches, e.MatchViewFor(id))
	}
	res.Shown = n
	if res.Total == 0 && res.Note == "" && teamQueries > 0 {
		res.Note = "No matches match the given filters."
	}
	if teamQueries == 2 && p.HomeTeam != "" && p.AwayTeam != "" {
		// two-team search: attach a head-to-head summary like the spec example
		ha, _ := e.HeadToHead(H2HParams{TeamA: p.HomeTeam, TeamB: p.AwayTeam,
			Competition: p.Competition, Season: p.Season, Limit: 0})
		res.HeadToHead = &ha.Summary
	}
	return res
}

func describeSearch(p SearchMatchesParams) string {
	var parts []string
	if p.Team != "" {
		parts = append(parts, "team="+p.Team)
	}
	if p.HomeTeam != "" {
		parts = append(parts, "home="+p.HomeTeam)
	}
	if p.AwayTeam != "" {
		parts = append(parts, "away="+p.AwayTeam)
	}
	if p.Competition != "" {
		parts = append(parts, "competition="+p.Competition)
	}
	if p.Season > 0 {
		parts = append(parts, fmt.Sprintf("season=%d", p.Season))
	}
	if p.DateFrom != "" {
		parts = append(parts, "from="+p.DateFrom)
	}
	if p.DateTo != "" {
		parts = append(parts, "to="+p.DateTo)
	}
	if p.Source != "" {
		parts = append(parts, "source="+p.Source)
	}
	if p.Round != "" {
		parts = append(parts, "round="+p.Round)
	}
	if p.Rivalry != "" {
		parts = append(parts, "rivalry="+p.Rivalry)
	}
	if len(parts) == 0 {
		return "all matches"
	}
	return strings.Join(parts, ", ")
}

func clampLimit(n, def, max int) int {
	if n <= 0 {
		return def
	}
	if n > max {
		return max
	}
	return n
}

func intersectIDs(a, b []int) []int {
	set := make(map[int]bool, len(b))
	for _, x := range b {
		set[x] = true
	}
	out := a[:0:0]
	for _, x := range a {
		if set[x] {
			out = append(out, x)
		}
	}
	return out
}

// deepestRound returns the deepest numbered round for a cup competition,
// optionally within one season.
func (e *Engine) deepestRound(comp string, season int) (int, bool) {
	maxRound, found := 0, false
	for _, id := range e.s.MatchesFor(comp, season, "") {
		m := &e.s.Matches[id]
		if n := roundNumber(m.Round); n > maxRound {
			maxRound, found = n, true
		}
	}
	return maxRound, found
}

func roundNumber(round string) int {
	n, err := strconv.Atoi(strings.TrimSpace(round))
	if err != nil {
		return -1
	}
	return n
}

// ---------------------------------------------------------------------------
// Head-to-head
// ---------------------------------------------------------------------------

// H2HParams are the inputs of the head_to_head tool.
type H2HParams struct {
	TeamA       string
	TeamB       string
	Competition string
	Season      int
	Source      string
	Limit       int
}

// H2HSummary aggregates a head-to-head record.
type H2HSummary struct {
	TeamA        string `json:"team_a"`
	TeamB        string `json:"team_b"`
	Total        int    `json:"total_matches"`
	AWins        int    `json:"a_wins"`
	BWins        int    `json:"b_wins"`
	Draws        int    `json:"draws"`
	AGoals       int    `json:"a_goals"`
	BGoals       int    `json:"b_goals"`
	FirstMeeting string `json:"first_meeting,omitempty"`
	LastMeeting  string `json:"last_meeting,omitempty"`
	Impaired     int    `json:"impaired_matches,omitempty"`
}

// H2HResult is the output of the head_to_head tool.
type H2HResult struct {
	Summary H2HSummary  `json:"summary"`
	Matches []MatchView `json:"matches"`
	Total   int         `json:"total"`
	Shown   int         `json:"shown"`
	Note    string      `json:"note,omitempty"`
}

// HeadToHead returns every match between two teams plus a win/draw/loss
// summary (from valid-score matches only).
func (e *Engine) HeadToHead(p H2HParams) (H2HResult, error) {
	res := H2HResult{}
	if strings.TrimSpace(p.TeamA) == "" || strings.TrimSpace(p.TeamB) == "" {
		return res, fmt.Errorf("head_to_head requires two team names")
	}
	ra := e.ResolveTeam(p.TeamA)
	rb := e.ResolveTeam(p.TeamB)
	if !ra.Found {
		return res, fmt.Errorf("no matches found for team %q (similar: %s)", p.TeamA, strings.Join(ra.Suggestions, ", "))
	}
	if !rb.Found {
		return res, fmt.Errorf("no matches found for team %q (similar: %s)", p.TeamB, strings.Join(rb.Suggestions, ", "))
	}

	f := MatchFilter{PairA: ra.Keys, PairB: rb.Keys, Season: p.Season, Source: p.Source}
	if p.Competition != "" {
		comp, ok := e.ResolveCompetition(p.Competition)
		if !ok {
			return res, fmt.Errorf("unknown competition %q", p.Competition)
		}
		f.Competition = comp
	}
	// A match can be indexed only under one side when the two queries resolve
	// to different key sets, so take the union and re-check the pair condition.
	union := append(append([]int{}, ra.MatchIDs...), rb.MatchIDs...)
	sort.Ints(union)
	seen := map[int]bool{}
	var cand []int
	for _, id := range union {
		if !seen[id] {
			seen[id] = true
			cand = append(cand, id)
		}
	}
	ids := e.applyFilter(cand, f)
	e.sortMatchesDesc(ids)

	res.Total = len(ids)
	limit := clampLimit(p.Limit, 50, 500)
	if limit > len(ids) {
		limit = len(ids)
	}

	sum := H2HSummary{
		TeamA: e.teamDisplayName(ra.Keys.Base),
		TeamB: e.teamDisplayName(rb.Keys.Base),
	}
	var first, last time.Time
	for _, id := range ids {
		m := &e.s.Matches[id]
		if !m.GoalsValid {
			sum.Impaired++
			continue
		}
		sum.Total++
		side := pairSide(m, ra.Keys, rb.Keys)
		aGoals, bGoals := m.AwayGoals, m.HomeGoals
		if side == 1 { // home is A
			aGoals, bGoals = m.HomeGoals, m.AwayGoals
		}
		sum.AGoals += aGoals
		sum.BGoals += bGoals
		switch {
		case aGoals > bGoals:
			sum.AWins++
		case bGoals > aGoals:
			sum.BWins++
		default:
			sum.Draws++
		}
		if !m.Date.IsZero() {
			if last.IsZero() || m.Date.After(last) {
				last = m.Date
			}
			if first.IsZero() || m.Date.Before(first) {
				first = m.Date
			}
		}
	}
	if !first.IsZero() {
		sum.FirstMeeting = first.Format("2006-01-02")
	}
	if !last.IsZero() {
		sum.LastMeeting = last.Format("2006-01-02")
	}
	for _, id := range ids[:limit] {
		res.Matches = append(res.Matches, e.MatchViewFor(id))
	}
	res.Shown = limit
	res.Summary = sum
	if sum.Impaired > 0 {
		res.Note = fmt.Sprintf("%d match(es) excluded from the summary because their scores are missing in the source data.", sum.Impaired)
	}
	return res, nil
}

// ---------------------------------------------------------------------------
// Derby matches
// ---------------------------------------------------------------------------

// DerbyMatchesParams are the inputs of the derby_matches tool.
type DerbyMatchesParams struct {
	Rivalry string // optional: restrict to one derby
	Season  int
	Team    string // optional: one of the two clubs
	Limit   int
}

// DerbyMatchesResult is the output of the derby_matches tool.
type DerbyMatchesResult struct {
	Rivalry   string      `json:"rivalry,omitempty"`
	Total     int         `json:"total"`
	Shown     int         `json:"shown"`
	Matches   []MatchView `json:"matches"`
	Rivalries []Rivalry   `json:"rivalries,omitempty"`
	Note      string      `json:"note,omitempty"`
}

// DerbyMatches lists matches between traditional rivals.
func (e *Engine) DerbyMatches(p DerbyMatchesParams) DerbyMatchesResult {
	res := DerbyMatchesResult{}
	limit := clampLimit(p.Limit, 50, 500)

	var rivals []Rivalry
	if p.Rivalry != "" {
		r, ok := e.ResolveRivalry(p.Rivalry)
		if !ok {
			res.Note = fmt.Sprintf("Unknown rivalry %q. Known: %s.", p.Rivalry, e.rivalryList())
			return res
		}
		rivals = []Rivalry{r}
		res.Rivalry = r.Name
	} else {
		rivals = Rivalries
	}

	var ids []int
	seen := map[int]bool{}
	for _, r := range rivals {
		a := textutil.NormalizeTeam(r.TeamA)
		b := textutil.NormalizeTeam(r.TeamB)
		// iterate via the team index of A, then verify the pair condition
		for _, id := range e.s.MatchesForKey(a.Keys[0]) {
			if seen[id] {
				continue
			}
			m := &e.s.Matches[id]
			if pairSide(m, a, b) != 0 {
				if p.Season > 0 && m.Season != p.Season {
					continue
				}
				if p.Team != "" {
					q := textutil.NormalizeTeam(p.Team)
					if !textutil.KeysIntersect(m.HomeKeys, q.Keys) && !textutil.KeysIntersect(m.AwayKeys, q.Keys) {
						continue
					}
				}
				seen[id] = true
				ids = append(ids, id)
			}
		}
	}
	e.sortMatchesDesc(ids)
	res.Total = len(ids)
	if limit > len(ids) {
		limit = len(ids)
	}
	for _, id := range ids[:limit] {
		res.Matches = append(res.Matches, e.MatchViewFor(id))
	}
	res.Shown = limit
	if len(rivals) == len(Rivalries) {
		res.Rivalries = e.rivalriesWithCounts()
	}
	return res
}

// ListRivalries returns the curated derby list with match counts.
func (e *Engine) ListRivalries() []Rivalry { return e.rivalriesWithCounts() }

func (e *Engine) rivalriesWithCounts() []Rivalry {
	out := make([]Rivalry, len(Rivalries))
	copy(out, Rivalries)
	for i := range out {
		a := textutil.NormalizeTeam(out[i].TeamA)
		b := textutil.NormalizeTeam(out[i].TeamB)
		count := 0
		for _, id := range e.s.MatchesForKey(a.Keys[0]) {
			if pairSide(&e.s.Matches[id], a, b) != 0 {
				count++
			}
		}
		out[i].Matches = count
		out[i].TeamADisplay = e.teamDisplayName(a.Base)
		out[i].TeamBDisplay = e.teamDisplayName(b.Base)
	}
	return out
}

func (e *Engine) rivalryList() string {
	parts := make([]string, 0, len(Rivalries))
	for _, r := range Rivalries {
		parts = append(parts, r.ID+" ("+r.Name+")")
	}
	return strings.Join(parts, ", ")
}

func (e *Engine) competitionList() string {
	parts := make([]string, 0)
	for _, c := range e.s.Competitions() {
		parts = append(parts, c.ID)
	}
	return strings.Join(parts, ", ")
}

// ---------------------------------------------------------------------------
// Teams & competitions listing
// ---------------------------------------------------------------------------

// TeamView describes one canonical team.
type TeamView struct {
	Base         string `json:"base"`
	DisplayName  string `json:"display_name"`
	States       string `json:"states,omitempty"`
	Matches      int    `json:"matches"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
	FirstSeen    string `json:"first_seen,omitempty"`
	LastSeen     string `json:"last_seen,omitempty"`
	Competitions string `json:"competitions,omitempty"`
}

// ListTeamsResult is the output of the list_teams tool.
type ListTeamsResult struct {
	Total int        `json:"total"`
	Shown int        `json:"shown"`
	Teams []TeamView `json:"teams"`
	Limit int        `json:"limit"`
	Note  string     `json:"note,omitempty"`
}

// ListTeams returns the canonical team directory, optionally filtered by
// competition or season.
func (e *Engine) ListTeams(competition string, season, limit int) ListTeamsResult {
	res := ListTeamsResult{Limit: clampLimit(limit, 100, 1000)}
	dir := e.s.TeamDirectory()

	comp := ""
	if competition != "" {
		c, ok := e.ResolveCompetition(competition)
		if !ok {
			res.Note = fmt.Sprintf("Unknown competition %q. Available: %s.", competition, e.competitionList())
			return res
		}
		comp = c
	}

	// Restrict the directory to teams active under the filters.
	allowed := map[string]bool{}
	for _, id := range e.s.MatchesFor(comp, season, "") {
		m := &e.s.Matches[id]
		allowed[m.HomeBase] = true
		allowed[m.AwayBase] = true
	}

	for _, t := range dir {
		if len(allowed) > 0 && !allowed[t.Base] {
			continue
		}
		tv := TeamView{
			Base:         t.Base,
			DisplayName:  t.DisplayName,
			Matches:      t.Matches,
			GoalsFor:     t.GoalsFor,
			GoalsAgainst: t.GoalsAgainst,
		}
		if season > 0 || comp != "" {
			// recompute within the filter
			rec := e.computeRecordForTeam(t.Base, comp, season)
			tv.Matches = rec.Matches
			tv.GoalsFor = rec.GoalsFor
			tv.GoalsAgainst = rec.GoalsAgainst
		}
		if len(t.States) > 0 {
			states := make([]string, 0, len(t.States))
			for st := range t.States {
				states = append(states, strings.ToUpper(st))
			}
			sort.Strings(states)
			tv.States = strings.Join(states, ", ")
		}
		if !t.FirstSeen.IsZero() {
			tv.FirstSeen = t.FirstSeen.Format("2006-01-02")
			tv.LastSeen = t.LastSeen.Format("2006-01-02")
		}
		if len(t.Comps) > 0 {
			comps := make([]string, 0, len(t.Comps))
			for c := range t.Comps {
				comps = append(comps, displayCompetition(c))
			}
			sort.Strings(comps)
			tv.Competitions = strings.Join(comps, "; ")
		}
		res.Total++
		if res.Shown < res.Limit {
			res.Teams = append(res.Teams, tv)
			res.Shown++
		}
	}
	return res
}

// teamRecord is a minimal win/draw/loss tally used internally.
type teamRecord struct {
	Matches, Wins, Draws, Losses int
	GoalsFor, GoalsAgainst       int
}

// computeRecordForTeam tallies one team's record under optional filters.
func (e *Engine) computeRecordForTeam(base, comp string, season int) teamRecord {
	var rec teamRecord
	keys := textutil.NormalizeTeam(base).Keys
	for _, id := range e.s.MatchesFor(comp, season, "") {
		m := &e.s.Matches[id]
		side := 0
		if textutil.KeysIntersect(m.HomeKeys, keys) {
			side = 1
		} else if textutil.KeysIntersect(m.AwayKeys, keys) {
			side = 2
		}
		if side == 0 {
			continue
		}
		rec.Matches++
		if !m.GoalsValid {
			continue
		}
		gf, ga := m.AwayGoals, m.HomeGoals
		if side == 1 {
			gf, ga = m.HomeGoals, m.AwayGoals
		}
		rec.GoalsFor += gf
		rec.GoalsAgainst += ga
		switch {
		case gf > ga:
			rec.Wins++
		case gf == ga:
			rec.Draws++
		default:
			rec.Losses++
		}
	}
	return rec
}

// CompetitionView describes one competition.
type CompetitionView struct {
	ID           string   `json:"id"`
	Display      string   `json:"display"`
	Type         string   `json:"type"` // league | cup
	Matches      int      `json:"matches"`
	Seasons      string   `json:"seasons"`
	Sources      string   `json:"sources"`
	Stages       []string `json:"stages,omitempty"`
	DeepestRound int      `json:"deepest_round,omitempty"`
}

// ListCompetitionsResult is the output of the list_competitions tool.
type ListCompetitionsResult struct {
	Competitions []CompetitionView `json:"competitions"`
	Note         string            `json:"note,omitempty"`
}

// ListCompetitions summarises every competition in the corpus.
func (e *Engine) ListCompetitions() ListCompetitionsResult {
	res := ListCompetitionsResult{}
	for _, c := range e.s.Competitions() {
		cv := CompetitionView{
			ID:      c.ID,
			Display: c.Display,
			Type:    "league",
			Matches: c.Matches,
			Stages:  c.Stages,
		}
		if IsCup(c.ID) {
			cv.Type = "cup"
			cv.DeepestRound = c.MaxRound
		}
		if c.MinSeason > 0 {
			if c.MinSeason == c.MaxSeason {
				cv.Seasons = strconv.Itoa(c.MinSeason)
			} else {
				cv.Seasons = fmt.Sprintf("%d-%d", c.MinSeason, c.MaxSeason)
			}
		}
		srcs := make([]string, 0, len(c.Sources))
		for src, n := range c.Sources {
			srcs = append(srcs, fmt.Sprintf("%s (%d)", src, n))
		}
		sort.Strings(srcs)
		cv.Sources = strings.Join(srcs, "; ")
		res.Competitions = append(res.Competitions, cv)
	}
	res.Note = "Cup competitions (Copa do Brasil, Libertadores) are knockout formats: use cup_summary for their round/stage structure instead of a league table."
	return res
}

// ---------------------------------------------------------------------------
// Dataset info
// ---------------------------------------------------------------------------

// FileView describes one loaded CSV file.
type FileView struct {
	File        string `json:"file"`
	Description string `json:"description"`
	Rows        int    `json:"rows"`
	Kept        int    `json:"records_kept"`
	Impaired    int    `json:"impaired_records"`
}

// DatasetInfoResult is the output of the dataset_info tool.
type DatasetInfoResult struct {
	DataDir        string     `json:"data_dir"`
	Files          []FileView `json:"files"`
	TotalMatches   int        `json:"total_matches"`
	TotalPlayers   int        `json:"total_players"`
	TotalTeams     int        `json:"total_teams"`
	SeasonRange    string     `json:"season_range"`
	Competitions   []string   `json:"competitions"`
	LoadDurationMs int64      `json:"load_duration_ms"`
	Notes          []string   `json:"notes"`
}

var fileDescriptions = map[string]string{
	"Brasileirao_Matches.csv":        "Brasileirão Série A matches 2012-2022 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro, CC BY 4.0)",
	"novo_campeonato_brasileiro.csv": "Campeonato Brasileiro 2003-2019 with stadiums (Kaggle: macedojleo/campeonato-brasileiro-2003-a-2019, CC BY 4.0)",
	"Brazilian_Cup_Matches.csv":      "Copa do Brasil matches 2012-2021 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro, CC BY 4.0)",
	"Libertadores_Matches.csv":       "Copa Libertadores matches 2013-2022 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro, CC BY 4.0)",
	"BR-Football-Dataset.csv":        "Extended match statistics for Série A/B/C and Copa do Brasil 2014-2023 (Kaggle: cuecacuela/brazilian-football-matches, CC0)",
	"fifa_data.csv":                  "FIFA player database, 18,207 players (Kaggle: youssefelbadry10/fifa-players-data, Apache 2.0)",
}

// DatasetInfo summarises the loaded corpus and its data-quality caveats.
func (e *Engine) DatasetInfo() DatasetInfoResult {
	res := DatasetInfoResult{DataDir: e.s.Dir, TotalMatches: len(e.s.Matches), TotalPlayers: len(e.s.Players)}
	for _, f := range e.s.Files {
		res.Files = append(res.Files, FileView{
			File: f.File, Description: fileDescriptions[f.File],
			Rows: f.Rows, Kept: f.Kept, Impaired: f.Impaired,
		})
	}
	res.TotalTeams = len(e.s.TeamDirectory())
	seasons := e.s.SortedSeasons()
	if len(seasons) > 0 {
		res.SeasonRange = fmt.Sprintf("%d-%d", seasons[0], seasons[len(seasons)-1])
	}
	for _, c := range e.s.Competitions() {
		res.Competitions = append(res.Competitions, c.Display)
	}
	res.LoadDurationMs = e.s.LoadDuration().Milliseconds()
	res.Notes = []string{
		"The match files are independent datasets: overlapping competitions/seasons can contain different records (e.g. the 2012-2019 Brasileirão appears in three files with different match lists). Every match is tagged with its source file; league_standings and compare_seasons use one primary source per season and say so.",
		"Rows whose scores could not be parsed (\"NA\" or \"-\") are kept for listing but excluded from goal-based statistics.",
		"Team names are normalised across files (accents, state suffixes like \"-SP\", club-type words). Use list_teams to see canonical names and their variants.",
		"Top scorers cannot be computed: the match files contain no goalscorer names.",
		"The FIFA player dataset covers a subset of clubs; some Brazilian clubs (e.g. Flamengo, Palmeiras, São Paulo) have no player entries.",
	}
	return res
}
