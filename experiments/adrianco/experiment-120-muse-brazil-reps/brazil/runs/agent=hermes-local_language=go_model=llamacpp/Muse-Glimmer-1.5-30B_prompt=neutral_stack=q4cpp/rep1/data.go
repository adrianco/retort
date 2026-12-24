package main

import (
	"encoding/csv"
	"fmt"
	"io"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
)

// Match is one unified record across all five match CSVs.
type Match struct {
	Date        time.Time `json:"date"`
	Season      int       `json:"season"`
	Home        string    `json:"home_team"`
	Away        string    `json:"away_team"`
	HomeKey     string    `json:"-"`
	AwayKey     string    `json:"-"`
	HomeGoal    int       `json:"home_goal"`
	AwayGoal    int       `json:"away_goal"`
	HasScore    bool      `json:"has_score"`
	Competition string    `json:"competition"`
	Round       string    `json:"round,omitempty"`
	Stage       string    `json:"stage,omitempty"`
	Source      string    `json:"source"`
	Arena       string    `json:"arena,omitempty"`
	HomeCorners int       `json:"home_corners,omitempty"`
	AwayCorners int       `json:"away_corners,omitempty"`
	HomeShots   int       `json:"home_shots,omitempty"`
	AwayShots   int       `json:"away_shots,omitempty"`
}

// Player is a subset of the FIFA dataset (identity + ratings).
type Player struct {
	ID          int    `json:"id"`
	Name        string `json:"name"`
	Age         int    `json:"age,omitempty"`
	Nationality string `json:"nationality"`
	Overall     int    `json:"overall,omitempty"`
	Potential   int    `json:"potential,omitempty"`
	Club        string `json:"club"`
	Position    string `json:"position"`
	Jersey      int    `json:"jersey_number,omitempty"`
	Height      string `json:"height,omitempty"`
	Weight      string `json:"weight,omitempty"`
	Foot        string `json:"preferred_foot,omitempty"`
}

type Store struct {
	Matches []Match
	Players []Player
	Counts  map[string]int // rows successfully parsed per file, before dedup
}

func parseDateStr(s string) (time.Time, bool) {
	s = strings.TrimSpace(s)
	for _, layout := range dateLayouts {
		if t, err := time.Parse(layout, s); err == nil {
			return time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, time.UTC), true
		}
	}
	return time.Time{}, false
}

func parseGoal(s string) (int, bool) {
	s = strings.TrimSpace(s)
	if s == "" || s == "NA" || s == "-" {
		return 0, false
	}
	if f, err := strconv.ParseFloat(s, 64); err == nil {
		return int(math.Round(f)), true
	}
	n, err := strconv.Atoi(s)
	if err != nil {
		return 0, false
	}
	return n, true
}

func parseInt(s string) int {
	n, _ := strconv.Atoi(strings.TrimSpace(s))
	return n
}
func parseFloatInt(s string) int {
	if f, err := strconv.ParseFloat(strings.TrimSpace(s), 64); err == nil {
		return int(math.Round(f))
	}
	return 0
}

func openCSV(path string) (*csv.Reader, *os.File, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, nil, err
	}
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1
	r.TrimLeadingSpace = true
	r.LazyQuotes = true
	// Skip UTF-8 BOM on the first record by reading via a wrapper is
	// overkill; strip BOM from the header below instead.
	return r, f, nil
}

func readHeader(r *csv.Reader) (map[string]int, error) {
	hdr, err := r.Read()
	if err != nil {
		return nil, err
	}
	m := make(map[string]int, len(hdr))
	for i, h := range hdr {
		m[strings.TrimPrefix(strings.TrimSpace(h), "\ufeff")] = i
	}
	return m, nil
}

func get(rec []string, hdr map[string]int, name string) string {
	if i, ok := hdr[name]; ok && i < len(rec) {
		return strings.TrimSpace(rec[i])
	}
	return ""
}

func makeMatch(dateStr, seasonStr, homeRaw, awayRaw, hgStr, agStr, comp, round, stage, source, arena string, extra map[string]int, rec []string) (Match, bool) {
	d, ok := parseDateStr(dateStr)
	if !ok {
		return Match{}, false
	}
	hg, hgOK := parseGoal(hgStr)
	ag, agOK := parseGoal(agStr)
	if !hgOK || !agOK {
		return Match{}, false // unscored rows (NA/-) are unusable for stats
	}
	season := parseInt(seasonStr)
	if season == 0 {
		season = d.Year()
	}
	h, a := NormalizeTeam(homeRaw), NormalizeTeam(awayRaw)
	if h.Name == "" || a.Name == "" {
		return Match{}, false
	}
	m := Match{Date: d, Season: season, Home: h.Name, Away: a.Name, HomeKey: h.Key, AwayKey: a.Key,
		HomeGoal: hg, AwayGoal: ag, HasScore: true, Competition: comp, Round: round, Stage: stage, Source: source, Arena: arena}
	if extra != nil && rec != nil {
		if i, ok := extra["home_corner"]; ok && i < len(rec) {
			m.HomeCorners = parseFloatInt(rec[i])
		}
		if i, ok := extra["away_corner"]; ok && i < len(rec) {
			m.AwayCorners = parseFloatInt(rec[i])
		}
		if i, ok := extra["home_shots"]; ok && i < len(rec) {
			m.HomeShots = parseFloatInt(rec[i])
		}
		if i, ok := extra["away_shots"]; ok && i < len(rec) {
			m.AwayShots = parseFloatInt(rec[i])
		}
	}
	return m, true
}

// LoadStore loads every CSV in dir (the kaggle folder) that it recognises.
// Missing files are skipped; at least one match or player file is required.
func LoadStore(dir string) (*Store, error) {
	s := &Store{Counts: map[string]int{}}
	files := []struct {
		name string
		load func(string) error
	}{
		{"Brasileirao_Matches.csv", func(p string) error { return s.loadBrasileirao(p) }},
		{"Brazilian_Cup_Matches.csv", func(p string) error { return s.loadCup(p) }},
		{"Libertadores_Matches.csv", func(p string) error { return s.loadLibertadores(p) }},
		{"BR-Football-Dataset.csv", func(p string) error { return s.loadBRDataset(p) }},
		{"novo_campeonato_brasileiro.csv", func(p string) error { return s.loadNovo(p) }},
		{"fifa_data.csv", func(p string) error { return s.loadPlayers(p) }},
	}
	loaded := 0
	for _, f := range files {
		p := filepath.Join(dir, f.name)
		if _, err := os.Stat(p); err != nil {
			continue
		}
		if err := f.load(p); err != nil {
			return nil, fmt.Errorf("loading %s: %w", f.name, err)
		}
		loaded++
	}
	if loaded == 0 {
		return nil, fmt.Errorf("no recognised CSV files found in %s", dir)
	}
	s.dedupMatches()
	sort.SliceStable(s.Matches, func(i, j int) bool {
		if !s.Matches[i].Date.Equal(s.Matches[j].Date) {
			return s.Matches[i].Date.Before(s.Matches[j].Date)
		}
		return s.Matches[i].Home < s.Matches[j].Home
	})
	return s, nil
}

// dedupMatches removes duplicate fixtures reported by overlapping sources
// (same canonical teams, score and competition). Dates can differ by a day
// between sources (local vs UTC kick-off), so a duplicate is a fixture with
// the same key within 2 days of an already-kept one; the row with extra
// detail (arena / corner data) is preferred.
func (s *Store) dedupMatches() {
	seen := make(map[string][]int)
	out := make([]Match, 0, len(s.Matches))
	for _, m := range s.Matches {
		key := fmt.Sprintf("%s|%s|%d|%d|%s", m.HomeKey, m.AwayKey, m.HomeGoal, m.AwayGoal, m.Competition)
		dup := false
		for _, idx := range seen[key] {
			if d := int(math.Abs(m.Date.Sub(out[idx].Date).Hours() / 24)); d <= 2 {
				dup = true
				if m.Arena != "" || m.HomeCorners > 0 {
					out[idx] = m
				}
				break
			}
		}
		if dup {
			continue
		}
		seen[key] = append(seen[key], len(out))
		out = append(out, m)
	}
	s.Matches = out
}

func (s *Store) loadBrasileirao(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		if m, ok := makeMatch(get(rec, hdr, "datetime"), get(rec, hdr, "season"), get(rec, hdr, "home_team"), get(rec, hdr, "away_team"),
			get(rec, hdr, "home_goal"), get(rec, hdr, "away_goal"), "Brasileirao", get(rec, hdr, "round"), "", "Brasileirao_Matches.csv", "", nil, rec); ok {
			s.Matches = append(s.Matches, m)
			s.Counts["Brasileirao_Matches.csv"]++
		}
	}
	return nil
}

func (s *Store) loadCup(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		if m, ok := makeMatch(get(rec, hdr, "datetime"), get(rec, hdr, "season"), get(rec, hdr, "home_team"), get(rec, hdr, "away_team"),
			get(rec, hdr, "home_goal"), get(rec, hdr, "away_goal"), "Copa do Brasil", get(rec, hdr, "round"), "", "Brazilian_Cup_Matches.csv", "", nil, rec); ok {
			s.Matches = append(s.Matches, m)
			s.Counts["Brazilian_Cup_Matches.csv"]++
		}
	}
	return nil
}

func (s *Store) loadLibertadores(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		if m, ok := makeMatch(get(rec, hdr, "datetime"), get(rec, hdr, "season"), get(rec, hdr, "home_team"), get(rec, hdr, "away_team"),
			get(rec, hdr, "home_goal"), get(rec, hdr, "away_goal"), "Copa Libertadores", "", get(rec, hdr, "stage"), "Libertadores_Matches.csv", "", nil, rec); ok {
			s.Matches = append(s.Matches, m)
			s.Counts["Libertadores_Matches.csv"]++
		}
	}
	return nil
}

func (s *Store) loadBRDataset(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		if m, ok := makeMatch(get(rec, hdr, "date"), "", get(rec, hdr, "home"), get(rec, hdr, "away"),
			get(rec, hdr, "home_goal"), get(rec, hdr, "away_goal"), NormalizeCompetition(get(rec, hdr, "tournament")), "", "", "BR-Football-Dataset.csv", "", hdr, rec); ok {
			s.Matches = append(s.Matches, m)
			s.Counts["BR-Football-Dataset.csv"]++
		}
	}
	return nil
}

func (s *Store) loadNovo(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		if m, ok := makeMatch(get(rec, hdr, "Data"), get(rec, hdr, "Ano"), get(rec, hdr, "Equipe_mandante"), get(rec, hdr, "Equipe_visitante"),
			get(rec, hdr, "Gols_mandante"), get(rec, hdr, "Gols_visitante"), "Brasileirao", get(rec, hdr, "Rodada"), "", "novo_campeonato_brasileiro.csv", get(rec, hdr, "Arena"), nil, rec); ok {
			s.Matches = append(s.Matches, m)
			s.Counts["novo_campeonato_brasileiro.csv"]++
		}
	}
	return nil
}

func (s *Store) loadPlayers(path string) error {
	r, f, err := openCSV(path)
	if err != nil {
		return err
	}
	defer f.Close()
	hdr, err := readHeader(r)
	if err != nil {
		return err
	}
	for {
		rec, err := r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			continue
		}
		name := get(rec, hdr, "Name")
		if name == "" {
			continue
		}
		p := Player{ID: parseInt(get(rec, hdr, "ID")), Name: name, Age: parseInt(get(rec, hdr, "Age")),
			Nationality: get(rec, hdr, "Nationality"), Overall: parseInt(get(rec, hdr, "Overall")),
			Potential: parseInt(get(rec, hdr, "Potential")), Club: get(rec, hdr, "Club"),
			Position: strings.ToUpper(strings.TrimSpace(get(rec, hdr, "Position"))),
			Jersey:   parseInt(get(rec, hdr, "Jersey Number")), Height: get(rec, hdr, "Height"),
			Weight: get(rec, hdr, "Weight"), Foot: get(rec, hdr, "Preferred Foot")}
		s.Players = append(s.Players, p)
		s.Counts["fifa_data.csv"]++
	}
	return nil
}

// ---- Query engine ----

type MatchQuery struct {
	Team, Opponent, Competition string
	Season                      int
	From, To                    time.Time // inclusive, zero = unbounded
	Limit                       int
}

func (s *Store) SearchMatches(q MatchQuery) []Match {
	var out []Match
	tKey := ""
	if strings.TrimSpace(q.Team) != "" {
		tKey = NormalizeTeam(q.Team).Key
	}
	oKey := ""
	if strings.TrimSpace(q.Opponent) != "" {
		oKey = NormalizeTeam(q.Opponent).Key
	}
	comp := NormalizeCompetition(q.Competition)
	for _, m := range s.Matches {
		if q.Season != 0 && m.Season != q.Season {
			continue
		}
		if comp != "" && q.Competition != "" && m.Competition != comp {
			continue
		}
		if !q.From.IsZero() && m.Date.Before(q.From) {
			continue
		}
		if !q.To.IsZero() && m.Date.After(q.To) {
			continue
		}
		if tKey != "" && !teamMatches(tKey, m.HomeKey) && !teamMatches(tKey, m.AwayKey) {
			continue
		}
		if oKey != "" && !teamMatches(oKey, m.HomeKey) && !teamMatches(oKey, m.AwayKey) {
			continue
		}
		if tKey != "" && oKey != "" {
			pair := (teamMatches(tKey, m.HomeKey) && teamMatches(oKey, m.AwayKey)) ||
				(teamMatches(tKey, m.AwayKey) && teamMatches(oKey, m.HomeKey))
			if !pair {
				continue
			}
		}
		out = append(out, m)
	}
	if q.Limit > 0 && len(out) > q.Limit {
		out = out[:q.Limit]
	}
	return out
}

type TeamRecord struct {
	Team             string `json:"team"`
	Wins             int    `json:"wins"`
	Draws            int    `json:"draws"`
	Losses           int    `json:"losses"`
	GoalsFor         int    `json:"goals_for"`
	GoalsAgainst     int    `json:"goals_against"`
	Matches          int    `json:"matches"`
	HomeWins         int    `json:"home_wins"`
	HomeDraws        int    `json:"home_draws"`
	HomeLosses       int    `json:"home_losses"`
	AwayWins         int    `json:"away_wins"`
	AwayDraws        int    `json:"away_draws"`
	AwayLosses       int    `json:"away_losses"`
	HomeGoalsFor     int    `json:"home_goals_for"`
	HomeGoalsAgainst int    `json:"home_goals_against"`
	AwayGoalsFor     int    `json:"away_goals_for"`
	AwayGoalsAgainst int    `json:"away_goals_against"`
}

func (r TeamRecord) WinRate() float64 {
	if r.Matches == 0 {
		return 0
	}
	return float64(r.Wins) / float64(r.Matches)
}
