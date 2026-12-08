package store

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// Store is the immutable in-memory database built from the CSV files.
type Store struct {
	Dir     string
	Matches []Match
	Players []Player
	Files   []FileStats

	byTeamKey map[string][]int // normalized team key → match IDs
	bySeason  map[int][]int
	byComp    map[string][]int
	bySource  map[string][]int

	teams        map[string]*TeamInfo // base key → info
	playersByNat map[string][]int     // folded nationality → player IDs

	loadedAt time.Time
}

// NewStore loads all six datasets from dir (the data/kaggle directory) and
// builds the lookup indexes. It fails when a file is missing or unreadable.
func NewStore(dir string) (*Store, error) {
	s := &Store{
		Dir:          dir,
		byTeamKey:    map[string][]int{},
		bySeason:     map[int][]int{},
		byComp:       map[string][]int{},
		bySource:     map[string][]int{},
		teams:        map[string]*TeamInfo{},
		playersByNat: map[string][]int{},
	}

	type loader struct {
		file string
		fn   func(string) (FileStats, error)
	}
	loaders := []loader{
		{"Brasileirao_Matches.csv", s.loadBrasileirao},
		{"novo_campeonato_brasileiro.csv", s.loadNovoCampeonato},
		{"Brazilian_Cup_Matches.csv", s.loadCopaDoBrasil},
		{"Libertadores_Matches.csv", s.loadLibertadores},
		{"BR-Football-Dataset.csv", s.loadBRFootball},
		{"fifa_data.csv", s.loadFIFAPlayers},
	}
	for _, l := range loaders {
		path := filepath.Join(dir, l.file)
		if _, err := os.Stat(path); err != nil {
			return nil, fmt.Errorf("dataset %s: %w (looked in %s)", l.file, err, dir)
		}
		st, err := l.fn(path)
		if err != nil {
			return nil, fmt.Errorf("loading %s: %w", l.file, err)
		}
		s.Files = append(s.Files, st)
	}

	s.finalizeTeams()
	s.loadedAt = time.Now()
	return s, nil
}

// addMatch appends a match and updates all indexes. It returns the match ID
// (the index of the appended match in s.Matches).
func (s *Store) addMatch(m Match) int {
	m.ID = len(s.Matches)
	s.Matches = append(s.Matches, m)
	for _, k := range m.HomeKeys {
		s.byTeamKey[k] = append(s.byTeamKey[k], m.ID)
	}
	for _, k := range m.AwayKeys {
		if !containsKey(m.HomeKeys, k) {
			s.byTeamKey[k] = append(s.byTeamKey[k], m.ID)
		}
	}
	if m.Season > 0 {
		s.bySeason[m.Season] = append(s.bySeason[m.Season], m.ID)
	}
	s.byComp[m.Competition] = append(s.byComp[m.Competition], m.ID)
	s.bySource[m.Source] = append(s.bySource[m.Source], m.ID)
	return m.ID
}

func containsKey(keys []string, k string) bool {
	for _, x := range keys {
		if x == k {
			return true
		}
	}
	return false
}

// finalizeTeams builds the team directory (display name, states, records).
func (s *Store) finalizeTeams() {
	rawCount := map[string]map[string]int{} // base → raw → count
	for i := range s.Matches {
		m := &s.Matches[i]
		for _, side := range []struct {
			raw, base, state string
			goalFor, goalAg  int
		}{
			{m.HomeTeam, m.HomeBase, m.HomeState, m.HomeGoals, m.AwayGoals},
			{m.AwayTeam, m.AwayBase, m.AwayState, m.AwayGoals, m.HomeGoals},
		} {
			if side.base == "" {
				continue
			}
			t := s.teams[side.base]
			if t == nil {
				t = &TeamInfo{Base: side.base, States: map[string]int{}, Comps: map[string]int{}}
				s.teams[side.base] = t
			}
			t.Matches++
			if side.state != "" {
				t.States[side.state]++
			}
			if m.GoalsValid {
				t.GoalsFor += side.goalFor
				t.GoalsAgainst += side.goalAg
			}
			if !m.Date.IsZero() {
				if t.FirstSeen.IsZero() || m.Date.Before(t.FirstSeen) {
					t.FirstSeen = m.Date
				}
				if m.Date.After(t.LastSeen) {
					t.LastSeen = m.Date
				}
			}
			t.Comps[m.Competition]++
			if rawCount[side.base] == nil {
				rawCount[side.base] = map[string]int{}
			}
			rawCount[side.base][side.raw]++
		}
	}
	// Display name: most frequent raw spelling; ties prefer the longer
	// (more complete) name, then alphabetical.
	for base, counts := range rawCount {
		best := ""
		bestN := -1
		for raw, n := range counts {
			if n > bestN || (n == bestN && len(raw) > len(best)) {
				best, bestN = raw, n
			}
		}
		s.teams[base].DisplayName = best
	}
}

// Matches returns all matches.
func (s *Store) MatchesAll() []Match { return s.Matches }

// Players returns all players.
func (s *Store) PlayersAll() []Player { return s.Players }

// MatchAt returns the match with the given ID.
func (s *Store) MatchAt(id int) Match { return s.Matches[id] }

// PlayerAt returns the player with the given ID.
func (s *Store) PlayerAt(id int) Player { return s.Players[id] }

// MatchesForKey returns match IDs indexed under a normalized team key.
func (s *Store) MatchesForKey(key string) []int { return s.byTeamKey[key] }

// ForEachTeamKey iterates every indexed team key and its match IDs.
func (s *Store) ForEachTeamKey(fn func(key string, ids []int)) {
	for k, ids := range s.byTeamKey {
		fn(k, ids)
	}
}

// TeamKeysIndex lists every indexed team key (for suggestions).
func (s *Store) TeamKeysIndex() []string {
	out := make([]string, 0, len(s.byTeamKey))
	for k := range s.byTeamKey {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

// TeamInfo returns directory info for a canonical base key, or nil.
func (s *Store) TeamInfo(base string) *TeamInfo { return s.teams[base] }

// TeamDirectory returns all teams sorted by appearances (desc), then name.
func (s *Store) TeamDirectory() []*TeamInfo {
	out := make([]*TeamInfo, 0, len(s.teams))
	for _, t := range s.teams {
		out = append(out, t)
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Matches != out[j].Matches {
			return out[i].Matches > out[j].Matches
		}
		return out[i].Base < out[j].Base
	})
	return out
}

// CompInfo summarises one competition.
type CompInfo struct {
	ID        string
	Display   string
	Matches   int
	MinSeason int
	MaxSeason int
	Sources   map[string]int // source file → match count
	HasFinals bool           // cup-style round structure (deepest round = final phase)
	MaxRound  int            // deepest round number seen
	Stages    []string       // distinct stages (Libertadores), sorted
}

// Competitions returns one entry per competition, sorted by ID.
func (s *Store) Competitions() []CompInfo {
	ids := make([]string, 0, len(s.byComp))
	for id := range s.byComp {
		ids = append(ids, id)
	}
	sort.Strings(ids)

	out := make([]CompInfo, 0, len(ids))
	for _, id := range ids {
		ci := CompInfo{ID: id, Display: CompetitionDisplay[id], Sources: map[string]int{}}
		stages := map[string]bool{}
		for _, id := range s.byComp[id] {
			m := &s.Matches[id]
			ci.Matches++
			if m.Season > 0 {
				if ci.MinSeason == 0 || m.Season < ci.MinSeason {
					ci.MinSeason = m.Season
				}
				if m.Season > ci.MaxSeason {
					ci.MaxSeason = m.Season
				}
			}
			ci.Sources[m.Source]++
			if m.Stage != "" {
				stages[m.Stage] = true
			}
			if n := parseRoundNum(m.Round); n > ci.MaxRound {
				ci.MaxRound = n
			}
		}
		for st := range stages {
			ci.Stages = append(ci.Stages, st)
		}
		sort.Strings(ci.Stages)
		ci.HasFinals = ci.MaxRound > 0
		out = append(out, ci)
	}
	return out
}

func parseRoundNum(round string) int {
	n := 0
	for _, r := range round {
		if r < '0' || r > '9' {
			return 0
		}
		n = n*10 + int(r-'0')
	}
	return n
}

// SeasonsForComp returns the sorted distinct seasons of a competition.
func (s *Store) SeasonsForComp(comp string) []int {
	seen := map[int]bool{}
	var out []int
	for _, id := range s.byComp[comp] {
		if y := s.Matches[id].Season; y > 0 && !seen[y] {
			seen[y] = true
			out = append(out, y)
		}
	}
	sort.Ints(out)
	return out
}

// SourcesForComp returns source file → match count for a competition.
func (s *Store) SourcesForComp(comp string) map[string]int {
	out := map[string]int{}
	for _, id := range s.byComp[comp] {
		out[s.Matches[id].Source]++
	}
	return out
}

// MatchesFor returns match IDs for competition+season+source filters
// (empty string/0 means "any").
func (s *Store) MatchesFor(comp string, season int, source string) []int {
	var base []int
	if comp != "" {
		base = s.byComp[comp]
	} else if season > 0 {
		base = s.bySeason[season]
	} else {
		base = make([]int, len(s.Matches))
		for i := range base {
			base[i] = i
		}
	}
	out := base[:0:0]
	srcSet := map[string]bool{}
	if source != "" {
		for src := range s.bySource {
			if strings.EqualFold(src, source) || strings.Contains(strings.ToLower(src), strings.ToLower(source)) {
				srcSet[src] = true
			}
		}
		if len(srcSet) == 0 {
			return nil
		}
	}
	for _, id := range base {
		m := &s.Matches[id]
		if season > 0 && m.Season != season {
			continue
		}
		if source != "" && !srcSet[m.Source] {
			continue
		}
		out = append(out, id)
	}
	return out
}

// PlayersByNationality returns player IDs with the given folded nationality.
func (s *Store) PlayersByNationality(natKey string) []int { return s.playersByNat[natKey] }

// LoadDuration reports how long indexing took (diagnostics).
func (s *Store) LoadDuration() time.Duration { return time.Since(s.loadedAt) }
