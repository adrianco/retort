package main

import (
	"encoding/csv"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
)

// Match is one row unified across all five match files.
type Match struct {
	HomeTeam    string
	AwayTeam    string
	HomeKey     string // normalized key
	AwayKey     string
	HomeGoals   int
	AwayGoals   int
	Date        time.Time
	HasDate     bool
	Season      int
	Competition string // as found in source file
	Round       string
	Stage       string
	Source      string // file base name
	Stadium     string
	HomeCorners int
	AwayCorners int
	HomeAttacks int
	AwayAttacks int
	HomeShots   int
	AwayShots   int
	HasStats    bool
}

func (m Match) TotalGoals() int { return m.HomeGoals + m.AwayGoals }
func (m Match) Margin() int {
	if m.HomeGoals >= m.AwayGoals {
		return m.HomeGoals - m.AwayGoals
	}
	return m.AwayGoals - m.HomeGoals
}
func (m Match) WinnerKey() string {
	if m.HomeGoals > m.AwayGoals {
		return m.HomeKey
	}
	if m.AwayGoals > m.HomeGoals {
		return m.AwayKey
	}
	return ""
}
func (m Match) IsDraw() bool { return m.HomeGoals == m.AwayGoals }

// Player is one row of fifa_data.csv (key fields only; raw skill columns unused).
type Player struct {
	ID           int
	Name         string
	Age          int
	Nationality  string
	Overall      int
	Potential    int
	Club         string
	Position     string
	JerseyNumber int
	Height       string
	Weight       string
	Foot         string
	Value        string
	Wage         string
}

// Store holds all loaded data in memory. Queries are linear scans over ~24k
// matches / 18k players, well under the <2s / <5s budgets.
type Store struct {
	Matches []Match
	Players []Player
	Dir     string
}

func openCSV(path string) (*os.File, *csv.Reader, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, nil, err
	}
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1
	r.TrimLeadingSpace = true
	r.LazyQuotes = true
	return f, r, nil
}

// readHeader returns a lowercase-keyed header map; skips a BOM.
func readHeader(r *csv.Reader) (map[string]int, error) {
	hdr, err := r.Read()
	if err != nil {
		return nil, err
	}
	m := map[string]int{}
	for i, h := range hdr {
		h = strings.TrimSpace(strings.TrimPrefix(h, "\ufeff"))
		m[strings.ToLower(h)] = i
	}
	return m, nil
}

func get(row []string, hdr map[string]int, names ...string) string {
	for _, n := range names {
		if i, ok := hdr[strings.ToLower(n)]; ok && i < len(row) {
			return strings.TrimSpace(row[i])
		}
	}
	return ""
}

func makeMatch(home, away string, hg, ag int, date time.Time, hasDate bool, season int, comp, round, stage, source, stadium string) Match {
	hk, hd := NormalizeTeam(home)
	ak, ad := NormalizeTeam(away)
	return Match{HomeTeam: hd, AwayTeam: ad, HomeKey: hk, AwayKey: ak, HomeGoals: hg, AwayGoals: ag,
		Date: date, HasDate: hasDate, Season: season, Competition: comp, Round: round, Stage: stage, Source: source, Stadium: stadium}
}

func readAll(path string, fn func(hdr map[string]int, row []string) error) error {
	f, r, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return fmt.Errorf("%s: %w", path, err)
	}
	for {
		row, err := r.Read()
		if err == io.EOF {
			return nil
		}
		if err != nil {
			continue // tolerate malformed rows in Kaggle dumps
		}
		_ = fn(hdr, row)
	}
}

func loadBrasileirao(dir string) ([]Match, error) {
	var out []Match
	err := readAll(filepath.Join(dir, "Brasileirao_Matches.csv"), func(h map[string]int, row []string) error {
		hg, ok1 := ParseInt(get(row, h, "home_goal"))
		ag, ok2 := ParseInt(get(row, h, "away_goal"))
		if !ok1 || !ok2 || get(row, h, "home_team") == "" {
			return nil
		}
		d, _ := ParseDate(get(row, h, "datetime"))
		season, _ := ParseInt(get(row, h, "season"))
		if season == 0 && d.IsZero() {
			return nil
		}
		if season == 0 {
			season = d.Year()
		}
		out = append(out, makeMatch(get(row, h, "home_team"), get(row, h, "away_team"), hg, ag, d, !d.IsZero(), season, "Brasileirão", get(row, h, "round"), "", "Brasileirao_Matches.csv", ""))
		return nil
	})
	return out, err
}

func loadBrazilianCup(dir string) ([]Match, error) {
	var out []Match
	err := readAll(filepath.Join(dir, "Brazilian_Cup_Matches.csv"), func(h map[string]int, row []string) error {
		hg, ok1 := ParseInt(get(row, h, "home_goal"))
		ag, ok2 := ParseInt(get(row, h, "away_goal"))
		if !ok1 || !ok2 || get(row, h, "home_team") == "" {
			return nil
		}
		d, _ := ParseDate(get(row, h, "datetime"))
		season, _ := ParseInt(get(row, h, "season"))
		if season == 0 && !d.IsZero() {
			season = d.Year()
		}
		out = append(out, makeMatch(get(row, h, "home_team"), get(row, h, "away_team"), hg, ag, d, !d.IsZero(), season, "Copa do Brasil", get(row, h, "round"), "", "Brazilian_Cup_Matches.csv", ""))
		return nil
	})
	return out, err
}

func loadLibertadores(dir string) ([]Match, error) {
	var out []Match
	err := readAll(filepath.Join(dir, "Libertadores_Matches.csv"), func(h map[string]int, row []string) error {
		hg, ok1 := ParseInt(get(row, h, "home_goal"))
		ag, ok2 := ParseInt(get(row, h, "away_goal"))
		if !ok1 || !ok2 || get(row, h, "home_team") == "" {
			return nil
		}
		d, _ := ParseDate(get(row, h, "datetime"))
		season, _ := ParseInt(get(row, h, "season"))
		if season == 0 && !d.IsZero() {
			season = d.Year()
		}
		out = append(out, makeMatch(get(row, h, "home_team"), get(row, h, "away_team"), hg, ag, d, !d.IsZero(), season, "Copa Libertadores", get(row, h, "round"), get(row, h, "stage"), "Libertadores_Matches.csv", ""))
		return nil
	})
	return out, err
}

func loadBRFootball(dir string) ([]Match, error) {
	var out []Match
	err := readAll(filepath.Join(dir, "BR-Football-Dataset.csv"), func(h map[string]int, row []string) error {
		hg, ok1 := ParseInt(get(row, h, "home_goal"))
		ag, ok2 := ParseInt(get(row, h, "away_goal"))
		if !ok1 || !ok2 || get(row, h, "home") == "" {
			return nil
		}
		d, _ := ParseDate(get(row, h, "date"))
		if tm := get(row, h, "time"); tm != "" && !d.IsZero() {
			if parsed, err := time.Parse("15:04:05", tm); err == nil {
				d = time.Date(d.Year(), d.Month(), d.Day(), parsed.Hour(), parsed.Minute(), parsed.Second(), 0, time.UTC)
			}
		}
		season := 0
		if !d.IsZero() {
			season = d.Year()
		}
		m := makeMatch(get(row, h, "home"), get(row, h, "away"), hg, ag, d, !d.IsZero(), season, get(row, h, "tournament"), "", "", "BR-Football-Dataset.csv", "")
		if hc, ok := ParseInt(get(row, h, "home_corner")); ok {
			m.HomeCorners, m.HasStats = hc, true
		}
		m.AwayCorners, _ = ParseInt(get(row, h, "away_corner"))
		m.HomeAttacks, _ = ParseInt(get(row, h, "home_attack"))
		m.AwayAttacks, _ = ParseInt(get(row, h, "away_attack"))
		m.HomeShots, _ = ParseInt(get(row, h, "home_shots"))
		m.AwayShots, _ = ParseInt(get(row, h, "away_shots"))
		out = append(out, m)
		return nil
	})
	return out, err
}

func loadNovoBrasileiro(dir string) ([]Match, error) {
	var out []Match
	err := readAll(filepath.Join(dir, "novo_campeonato_brasileiro.csv"), func(h map[string]int, row []string) error {
		hg, ok1 := ParseInt(get(row, h, "Gols_mandante"))
		ag, ok2 := ParseInt(get(row, h, "Gols_visitante"))
		if !ok1 || !ok2 || get(row, h, "Equipe_mandante") == "" {
			return nil
		}
		d, _ := ParseDate(get(row, h, "Data"))
		season, _ := ParseInt(get(row, h, "Ano"))
		if season == 0 && !d.IsZero() {
			season = d.Year()
		}
		out = append(out, makeMatch(get(row, h, "Equipe_mandante"), get(row, h, "Equipe_visitante"), hg, ag, d, !d.IsZero(), season, "Brasileirão", get(row, h, "Rodada"), "", "novo_campeonato_brasileiro.csv", get(row, h, "Arena")))
		return nil
	})
	return out, err
}

func loadPlayers(dir string) ([]Player, error) {
	var out []Player
	err := readAll(filepath.Join(dir, "fifa_data.csv"), func(h map[string]int, row []string) error {
		name := get(row, h, "Name")
		if name == "" {
			return nil
		}
		p := Player{
			Name: name, Nationality: get(row, h, "Nationality"), Club: get(row, h, "Club"),
			Position: get(row, h, "Position"), Height: get(row, h, "Height"), Weight: get(row, h, "Weight"),
			Foot: get(row, h, "Preferred Foot"), Value: get(row, h, "Value"), Wage: get(row, h, "Wage"),
		}
		p.ID, _ = ParseInt(get(row, h, "ID"))
		p.Age, _ = ParseInt(get(row, h, "Age"))
		p.Overall, _ = ParseInt(get(row, h, "Overall"))
		p.Potential, _ = ParseInt(get(row, h, "Potential"))
		p.JerseyNumber, _ = ParseInt(get(row, h, "Jersey Number"))
		out = append(out, p)
		return nil
	})
	return out, err
}

// Load loads all six datasets. Missing files produce an error naming the file,
// so a partial checkout fails loudly instead of silently answering from half the data.
func Load(dir string) (*Store, error) {
	s := &Store{Dir: dir}
	loaders := []struct {
		name string
		fn   func(string) ([]Match, error)
	}{
		{"Brasileirao_Matches.csv", loadBrasileirao},
		{"Brazilian_Cup_Matches.csv", loadBrazilianCup},
		{"Libertadores_Matches.csv", loadLibertadores},
		{"BR-Football-Dataset.csv", loadBRFootball},
		{"novo_campeonato_brasileiro.csv", loadNovoBrasileiro},
	}
	for _, l := range loaders {
		ms, err := l.fn(dir)
		if err != nil {
			return nil, fmt.Errorf("loading %s: %w", l.name, err)
		}
		s.Matches = append(s.Matches, ms...)
	}
	players, err := loadPlayers(dir)
	if err != nil {
		return nil, fmt.Errorf("loading fifa_data.csv: %w", err)
	}
	s.Players = players
	sort.SliceStable(s.Matches, func(i, j int) bool {
		if !s.Matches[i].Date.Equal(s.Matches[j].Date) {
			return s.Matches[i].Date.Before(s.Matches[j].Date)
		}
		return s.Matches[i].HomeTeam < s.Matches[j].HomeTeam
	})
	// The same match often appears in several source files (e.g. a 2019
	// Brasileirão game in Brasileirao_Matches.csv, novo_campeonato_*.csv and
	// the Serie A slice of BR-Football-Dataset.csv), sometimes with the date
	// shifted by a day (time zones). Drop a match if an already-kept match in
	// the same competition group, season and fixture was played within two
	// days, keeping the first source, or standings double-count.
	type bucketKey struct {
		group, home, away string
		season            int
	}
	buckets := map[bucketKey][]time.Time{}
	var deduped []Match
	for _, m := range s.Matches {
		k := bucketKey{CompetitionGroup(m.Competition), m.HomeKey, m.AwayKey, m.Season}
		dup := false
		if m.HasDate {
			for _, d := range buckets[k] {
				if diff := m.Date.Sub(d); diff >= -48*time.Hour && diff <= 48*time.Hour {
					dup = true
					break
				}
			}
		}
		if dup {
			continue
		}
		if m.HasDate {
			buckets[k] = append(buckets[k], m.Date)
		}
		deduped = append(deduped, m)
	}
	s.Matches = deduped
	return s, nil
}

func (s *Store) Summary() map[string]any {
	byComp := map[string]int{}
	for _, m := range s.Matches {
		byComp[m.Competition]++
	}
	return map[string]any{
		"data_dir": s.Dir, "match_count": len(s.Matches), "player_count": len(s.Players),
		"matches_by_competition": byComp,
	}
}

// intArg / stringArg tolerate several alias spellings in tool arguments.
func strArg(args map[string]any, names ...string) string {
	for _, n := range names {
		if v, ok := args[n]; ok {
			if s, ok := v.(string); ok {
				return s
			}
		}
	}
	return ""
}
func intArg(args map[string]any, names ...string) (int, bool) {
	for _, n := range names {
		if v, ok := args[n]; ok {
			switch t := v.(type) {
			case float64:
				return int(t), true
			case string:
				if n, err := strconv.Atoi(strings.TrimSpace(t)); err == nil {
					return n, true
				}
			case int:
				return t, true
			case int64:
				return int(t), true
			}
		}
	}
	return 0, false
}
