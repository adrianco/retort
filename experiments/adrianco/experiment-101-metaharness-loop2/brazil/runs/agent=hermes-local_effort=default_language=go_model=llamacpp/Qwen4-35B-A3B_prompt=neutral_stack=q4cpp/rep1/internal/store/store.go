package store

import (
	"fmt"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// Match is a deduplicated, canonicalized match.
type Match struct {
	ID          int
	SourceFile  string
	Competition string
	Group       string
	Season      int
	Round       string
	Stage       string
	Date        time.Time
	DateStr     string
	HasDate     bool
	HomeTeam    string // canonical team key
	AwayTeam    string // canonical team key
	HomeGoals   int
	AwayGoals   int
	Played      bool
	HomeState   string
	AwayState   string
	Extra       map[string]string
}

// FileStats records what was loaded from each source file.
type FileStats struct {
	Path     string
	Rows     int
	Kept     int
	Played   int
	Unplayed int
	Seasons  []int
}

// Store is the in-memory knowledge base backing all queries.
type Store struct {
	Matches  []Match
	resolver *NameResolver

	teamMatches   map[string][]int // canonical team -> match indices
	compMatches   map[string][]int // canonical competition -> match indices
	seasonMatches map[int][]int    // season -> match indices

	players       []Player
	playerByID    map[int]*Player
	playersByClub map[string][]int // canonical club -> player indices
	playersByNat  map[string][]int // nationality -> player indices

	graph *Graph

	FileStats         []*FileStats
	DuplicatesRemoved int
	ScoreMismatches   int
	LoadDuration      time.Duration
	DataDir           string

	// cupMaxRound[competition+"|"+season] = highest round number seen, used
	// to identify cup finals (the dedicated cup file labels rounds 1..8 with
	// no textual "final" marker).
	cupMaxRound map[string]int
	// cupFinalRound marks competition|season keys whose highest round is a
	// genuine final: the round must be ≥ 5 and hold exactly one or two
	// fixtures (a two-legged final tie). Seasons with incomplete coverage
	// (e.g. 2021, which stops at round 4) are excluded.
	cupFinalRound map[string]bool
}

// Load reads every dataset from dataDir, resolves team names, deduplicates
// cross-file duplicates, and builds all indexes and the knowledge graph.
func Load(dataDir string) (*Store, error) {
	start := time.Now()
	s := &Store{
		resolver:      nil,
		teamMatches:   make(map[string][]int),
		compMatches:   make(map[string][]int),
		seasonMatches: make(map[int][]int),
		playerByID:    make(map[int]*Player),
		playersByClub: make(map[string][]int),
		playersByNat:  make(map[string][]int),
		cupMaxRound:   make(map[string]int),
		cupFinalRound: make(map[string]bool),
		DataDir:       dataDir,
	}

	type fileSpec struct {
		name   string
		parser func(string) ([]RawMatch, error)
	}
	specs := []fileSpec{
		{"Brasileirao_Matches.csv", parseBrasileirao},
		{"novo_campeonato_brasileiro.csv", parseNovo},
		{"Brazilian_Cup_Matches.csv", parseCup},
		{"Libertadores_Matches.csv", parseLibertadores},
		{"BR-Football-Dataset.csv", parseBRFootball},
	}

	var allRaw []RawMatch
	var rawNames []string
	for _, spec := range specs {
		path := filepath.Join(dataDir, spec.name)
		raws, err := spec.parser(path)
		if err != nil {
			return nil, fmt.Errorf("loading %s: %w", spec.name, err)
		}
		fs := &FileStats{Path: spec.name, Rows: len(raws)}
		seasonSet := make(map[int]bool)
		for _, rm := range raws {
			rawNames = append(rawNames, rm.HomeRaw, rm.AwayRaw)
			if rm.Season > 0 {
				seasonSet[rm.Season] = true
			}
			if rm.Played {
				fs.Played++
			} else {
				fs.Unplayed++
			}
		}
		for season := range seasonSet {
			fs.Seasons = append(fs.Seasons, season)
		}
		sort.Ints(fs.Seasons)
		s.FileStats = append(s.FileStats, fs)
		allRaw = append(allRaw, raws...)
	}

	// Build the team-name resolver from the full corpus, then canonicalize.
	s.resolver = NewNameResolver(rawNames)
	for i := range allRaw {
		allRaw[i].HomeTeam = s.resolver.Canonical(allRaw[i].HomeRaw)
		allRaw[i].AwayTeam = s.resolver.Canonical(allRaw[i].AwayRaw)
	}

	kept, dups, mismatches := dedupMatches(allRaw)
	s.DuplicatesRemoved = dups
	s.ScoreMismatches = mismatches

	s.Matches = make([]Match, 0, len(kept))
	for i, rm := range kept {
		m := Match{
			ID:          i,
			SourceFile:  rm.SourceFile,
			Competition: rm.Competition,
			Group:       rm.Group,
			Season:      rm.Season,
			Round:       rm.Round,
			Stage:       rm.Stage,
			Date:        rm.Date,
			DateStr:     rm.DateStr,
			HasDate:     rm.HasDate,
			HomeTeam:    rm.HomeTeam,
			AwayTeam:    rm.AwayTeam,
			HomeGoals:   rm.HomeGoals,
			AwayGoals:   rm.AwayGoals,
			Played:      rm.Played,
			HomeState:   rm.HomeState,
			AwayState:   rm.AwayState,
			Extra:       rm.Extra,
		}
		s.Matches = append(s.Matches, m)
	}

	// Indexes.
	for i, m := range s.Matches {
		if m.HomeTeam != "" {
			s.teamMatches[m.HomeTeam] = append(s.teamMatches[m.HomeTeam], i)
		}
		if m.AwayTeam != "" && m.AwayTeam != m.HomeTeam {
			s.teamMatches[m.AwayTeam] = append(s.teamMatches[m.AwayTeam], i)
		}
		s.compMatches[m.Competition] = append(s.compMatches[m.Competition], i)
		if m.Season > 0 {
			s.seasonMatches[m.Season] = append(s.seasonMatches[m.Season], i)
		}
		if m.Group == GroupCup && m.Round != "" {
			key := m.Competition + "|" + fmt.Sprint(m.Season)
			if n, err := atoiSafe(m.Round); err == nil && n > s.cupMaxRound[key] {
				s.cupMaxRound[key] = n
			}
		}
	}

	// Identify genuine cup finals: the season's highest round must be ≥ 5 and
	// hold exactly one or two fixtures (a single two-legged final tie). This
	// excludes seasons whose coverage stops mid-tournament (2021 ends at
	// round 4 with 16 fixtures — clearly not a final).
	roundCounts := make(map[string]int)
	for _, m := range s.Matches {
		if m.Group == GroupCup && m.Round != "" && m.Season > 0 {
			if n, err := atoiSafe(m.Round); err == nil {
				roundCounts[m.Competition+"|"+fmt.Sprint(m.Season)+"|"+fmt.Sprint(n)]++
			}
		}
	}
	for key, maxRound := range s.cupMaxRound {
		if maxRound < 5 {
			continue
		}
		switch roundCounts[key+"|"+fmt.Sprint(maxRound)] {
		case 1, 2:
			s.cupFinalRound[key] = true
		}
	}

	// Players.
	players, err := parsePlayers(filepath.Join(dataDir, "fifa_data.csv"), s.resolver)
	if err != nil {
		return nil, fmt.Errorf("loading fifa_data.csv: %w", err)
	}
	s.players = players
	for i := range s.players {
		p := &s.players[i]
		s.playerByID[p.ID] = p
		if p.ClubCanonical != "" {
			s.playersByClub[p.ClubCanonical] = append(s.playersByClub[p.ClubCanonical], i)
		}
		if p.Nationality != "" {
			s.playersByNat[p.Nationality] = append(s.playersByNat[p.Nationality], i)
		}
	}

	s.graph = buildGraph(s)
	s.LoadDuration = time.Since(start)
	return s, nil
}

func atoiSafe(s string) (int, error) {
	n := 0
	if s == "" {
		return 0, fmt.Errorf("empty")
	}
	for _, r := range s {
		if r < '0' || r > '9' {
			return 0, fmt.Errorf("not a number: %q", s)
		}
		n = n*10 + int(r-'0')
	}
	return n, nil
}

type leagueKey struct {
	group      string
	season     int
	home, away string
}

type cupKey struct {
	group    string
	pairLow  string
	pairHigh string
}

// dedupMatches removes cross-file duplicates.
//
// League groups: the same (group, season, home, away) fixture can only exist
// once per season, so the higher-priority source wins; an unplayed (NA) match
// is upgraded when a played version exists in another source.
//
// Knockout groups (cup, libertadores): duplicates must also be within one day
// of each other (the BR-Football dataset's dates run a day ahead for the same
// fixtures) and are matched on the unordered team pair, so two-legged ties
// (~7 days apart) remain distinct.
func dedupMatches(raws []RawMatch) (kept []RawMatch, dups, mismatches int) {
	sorted := make([]RawMatch, len(raws))
	copy(sorted, raws)
	sort.SliceStable(sorted, func(i, j int) bool {
		return sorted[i].Priority < sorted[j].Priority
	})

	exact := make(map[leagueKey]int)
	cupIdx := make(map[cupKey][]int)

	for _, rm := range sorted {
		if leagueGroup(rm.Group) {
			k := leagueKey{group: rm.Group, season: rm.Season, home: rm.HomeTeam, away: rm.AwayTeam}
			if prevIdx, ok := exact[k]; ok {
				prev := &kept[prevIdx]
				if rm.Played && !prev.Played {
					*prev = rm // upgrade postponed/unplayed fixture with a result
					continue
				}
				dups++
				if rm.Played && prev.Played &&
					(rm.HomeGoals != prev.HomeGoals || rm.AwayGoals != prev.AwayGoals) {
					mismatches++
				}
				continue
			}
			exact[k] = len(kept)
			kept = append(kept, rm)
			continue
		}

		// Knockout / other groups: fuzzy match on unordered pair within ±1 day.
		low, high := rm.HomeTeam, rm.AwayTeam
		if low > high {
			low, high = high, low
		}
		k := cupKey{group: rm.Group, pairLow: low, pairHigh: high}
		dup := false
		for _, idx := range cupIdx[k] {
			c := &kept[idx]
			if !rm.HasDate || !c.HasDate {
				continue
			}
			diff := rm.Date.Sub(c.Date)
			if diff < 0 {
				diff = -diff
			}
			if diff > 24*time.Hour {
				continue
			}
			dup = true
			if rm.Played && !c.Played {
				*c = rm
			} else if rm.Played && c.Played &&
				(rm.HomeGoals != c.HomeGoals || rm.AwayGoals != c.AwayGoals) {
				mismatches++
			}
			break
		}
		if dup {
			dups++
			continue
		}
		cupIdx[k] = append(cupIdx[k], len(kept))
		kept = append(kept, rm)
	}
	return kept, dups, mismatches
}

// DisplayTeam returns the human-readable name for a canonical team key.
func (s *Store) DisplayTeam(canonical string) string {
	if s.resolver == nil {
		return TitleCaseTeam(canonical)
	}
	return s.resolver.Display(canonical)
}

// TeamMatches returns the indices of matches involving a canonical team.
func (s *Store) TeamMatches(canonical string) []int { return s.teamMatches[canonical] }

// CompetitionMatches returns the indices of matches in a canonical competition.
func (s *Store) CompetitionMatches(comp string) []int { return s.compMatches[comp] }

// AllTeams returns every canonical team key present in match data.
func (s *Store) AllTeams() []string {
	teams := make([]string, 0, len(s.teamMatches))
	for t := range s.teamMatches {
		teams = append(teams, t)
	}
	sort.Strings(teams)
	return teams
}

// AllCompetitions returns every canonical competition name in match data.
func (s *Store) AllCompetitions() []string {
	comps := make([]string, 0, len(s.compMatches))
	for c := range s.compMatches {
		comps = append(comps, c)
	}
	sort.Strings(comps)
	return comps
}

// Seasons returns every season with match data, sorted.
func (s *Store) Seasons() []int {
	seasons := make([]int, 0, len(s.seasonMatches))
	for season := range s.seasonMatches {
		seasons = append(seasons, season)
	}
	sort.Ints(seasons)
	return seasons
}

// TeamCount reports how many matches involve a canonical team.
func (s *Store) TeamCount(canonical string) int { return len(s.teamMatches[canonical]) }

// Players returns all players.
func (s *Store) Players() []Player { return s.players }

// Player returns a player by FIFA ID.
func (s *Store) Player(id int) (*Player, bool) {
	p, ok := s.playerByID[id]
	return p, ok
}

// PlayersAtClub returns players whose (canonicalized) club matches.
func (s *Store) PlayersAtClub(canonicalClub string) []Player {
	var out []Player
	for _, i := range s.playersByClub[canonicalClub] {
		out = append(out, s.players[i])
	}
	return out
}

// BrazilianClubsInFIFA returns FIFA clubs (canonical key -> display) that
// also appear as teams in the match data, with player counts. Used to answer
// "which players play for X" with useful suggestions when a club (e.g.
// Flamengo, which FIFA 19 did not license) has no players.
func (s *Store) BrazilianClubsInFIFA() []ClubInfo {
	var out []ClubInfo
	seen := make(map[string]bool)
	for canon, idxs := range s.playersByClub {
		if seen[canon] {
			continue
		}
		// Only clubs that are teams in the match data count as "Brazilian clubs".
		if _, ok := s.teamMatches[canon]; !ok {
			continue
		}
		seen[canon] = true
		avg := 0
		if len(idxs) > 0 {
			sum := 0
			for _, pi := range idxs {
				sum += s.players[pi].Overall
			}
			avg = sum / len(idxs)
		}
		out = append(out, ClubInfo{Canonical: canon, Display: s.DisplayTeam(canon), Players: len(idxs), AvgOverall: avg})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Players != out[j].Players {
			return out[i].Players > out[j].Players
		}
		return out[i].Display < out[j].Display
	})
	return out
}

// ClubInfo describes a club present in both the FIFA player data and match data.
type ClubInfo struct {
	Canonical  string
	Display    string
	Players    int
	AvgOverall int
}

// BrazilianPlayersAtBrazilianClubs groups Brazilian-nationality FIFA players
// by club, keeping only clubs that are teams in the match data. Returns
// clubs sorted by player count (desc), with average overall ratings — the
// data behind "Brazilian players at Brazilian clubs".
func (s *Store) BrazilianPlayersAtBrazilianClubs() []ClubInfo {
	counts := make(map[string]int)
	sums := make(map[string]int)
	for _, p := range s.Players() {
		if !strings.Contains(strings.ToLower(p.Nationality), "brazil") {
			continue
		}
		if _, ok := s.teamMatches[p.ClubCanonical]; !ok {
			continue
		}
		counts[p.ClubCanonical]++
		sums[p.ClubCanonical] += p.Overall
	}
	out := make([]ClubInfo, 0, len(counts))
	for canon, n := range counts {
		out = append(out, ClubInfo{
			Canonical:  canon,
			Display:    s.DisplayTeam(canon),
			Players:    n,
			AvgOverall: sums[canon] / n,
		})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Players != out[j].Players {
			return out[i].Players > out[j].Players
		}
		return out[i].Display < out[j].Display
	})
	return out
}

// competitionAliases maps user-supplied competition strings (accent- and
// case-insensitive) to canonical competition names.
var competitionAliases = map[string]string{
	"brasileirao":                  CompBrasileirao,
	"brasileirão":                  CompBrasileirao,
	"brasileirao serie a":          CompBrasileirao,
	"serie a":                      CompBrasileirao,
	"série a":                      CompBrasileirao,
	"campeonato brasileiro":        CompBrasileirao,
	"brazilian league":             CompBrasileirao,
	"brazilian serie a":            CompBrasileirao,
	"copa do brasil":               CompCopaDoBrasil,
	"copa do brasil ":              CompCopaDoBrasil,
	"brazilian cup":                CompCopaDoBrasil,
	"copa do brasll":               CompCopaDoBrasil, // (typo guard)
	"libertadores":                 CompLibertadores,
	"copa libertadores":            CompLibertadores,
	"copa libertadores da america": CompLibertadores,
	"conmebol libertadores":        CompLibertadores,
	"libertadores da america":      CompLibertadores,
	"serie b":                      CompSerieB,
	"série b":                      CompSerieB,
	"brasileirao serie b":          CompSerieB,
	"brazilian serie b":            CompSerieB,
	"serie c":                      CompSerieC,
	"série c":                      CompSerieC,
	"brasileirao serie c":          CompSerieC,
	"brazilian serie c":            CompSerieC,
}

// NormalizeCompetition maps a user-supplied competition string to a canonical
// competition name. It returns ok=false when the string matches nothing.
func NormalizeCompetition(query string) (string, bool) {
	q := strings.ToLower(strings.TrimSpace(query))
	q = strings.Join(strings.Fields(q), " ")
	if q == "" {
		return "", false
	}
	if canon, ok := competitionAliases[q]; ok {
		return canon, true
	}
	// Accent-insensitive retry.
	folded := strings.ToLower(StripAccents(q))
	if canon, ok := competitionAliases[folded]; ok {
		return canon, true
	}
	// Exact canonical name match.
	for _, name := range []string{CompBrasileirao, CompCopaDoBrasil, CompLibertadores, CompSerieB, CompSerieC} {
		if strings.EqualFold(q, name) || strings.EqualFold(folded, strings.ToLower(StripAccents(name))) {
			return name, true
		}
	}
	return "", false
}

// KnownCompetitions lists canonical competition names (for error messages).
func KnownCompetitions() []string {
	return []string{CompBrasileirao, CompCopaDoBrasil, CompLibertadores, CompSerieB, CompSerieC}
}

// ResolveTeam maps a user-supplied team query to a canonical team key. When
// the query is unknown, it returns suggestions (canonical keys whose name
// contains the query or vice versa).
func (s *Store) ResolveTeam(query string) (canonical string, suggestions []string, err error) {
	q := strings.TrimSpace(query)
	if q == "" {
		return "", nil, fmt.Errorf("empty team query")
	}
	canon := s.resolver.Canonical(q)
	if canon != "" {
		if _, ok := s.teamMatches[canon]; ok {
			return canon, nil, nil
		}
		// Known canonical key but no matches? Still accept (e.g. FIFA-only club).
		if _, ok := s.playersByClub[canon]; ok {
			return canon, nil, nil
		}
	}
	// Fuzzy: substring match against known teams (and FIFA clubs).
	qNorm := strings.ToLower(StripAccents(q))
	qNorm = strings.Join(strings.Fields(strings.ReplaceAll(qNorm, ".", " ")), " ")
	candidates := make(map[string]bool)
	for team := range s.teamMatches {
		tNorm := strings.ToLower(StripAccents(team))
		if strings.Contains(tNorm, qNorm) || strings.Contains(qNorm, tNorm) {
			candidates[team] = true
		}
	}
	for club := range s.playersByClub {
		cNorm := strings.ToLower(StripAccents(club))
		if strings.Contains(cNorm, qNorm) || strings.Contains(qNorm, cNorm) {
			candidates[club] = true
		}
	}
	for c := range candidates {
		suggestions = append(suggestions, c)
	}
	sort.Strings(suggestions)
	if len(suggestions) == 0 {
		return "", nil, fmt.Errorf("no team matching %q", query)
	}
	if len(suggestions) == 1 {
		return suggestions[0], nil, nil
	}
	return "", suggestions, fmt.Errorf("ambiguous team query %q", query)
}

// ResolveTeamDisplay resolves a query and returns its display name.
func (s *Store) ResolveTeamDisplay(query string) (display string, suggestions []string, err error) {
	canon, sugg, err := s.ResolveTeam(query)
	if err != nil {
		return "", sugg, err
	}
	return s.DisplayTeam(canon), sugg, nil
}

// IsFinal reports whether a match is a final: for the cup, the highest round
// number recorded for that competition+season; for Libertadores, stage "final".
func (s *Store) IsFinal(m Match) bool {
	if m.Group == GroupLibertadores {
		return m.Stage == "final"
	}
	if m.Group == GroupCup && m.Round != "" && m.Season > 0 {
		key := m.Competition + "|" + fmt.Sprint(m.Season)
		if !s.cupFinalRound[key] {
			return false
		}
		if max, ok := s.cupMaxRound[key]; ok {
			if n, err := atoiSafe(m.Round); err == nil {
				return n == max
			}
		}
	}
	return false
}
