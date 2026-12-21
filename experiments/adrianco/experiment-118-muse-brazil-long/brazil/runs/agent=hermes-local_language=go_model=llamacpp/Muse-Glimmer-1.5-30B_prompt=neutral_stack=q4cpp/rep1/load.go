package main

import (
	"encoding/csv"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

type Match struct {
	Date        time.Time `json:"date"`
	HomeTeam    string    `json:"home_team"`
	AwayTeam    string    `json:"away_team"`
	HomeGoals   int       `json:"home_goals"`
	AwayGoals   int       `json:"away_goals"`
	Season      int       `json:"season,omitempty"`
	Round       string    `json:"round,omitempty"`
	Competition string    `json:"competition"`
	Stage       string    `json:"stage,omitempty"`
	Source      string    `json:"source"`
	Venue       string    `json:"venue,omitempty"`
	HomeState   string    `json:"home_state,omitempty"`
	AwayState   string    `json:"away_state,omitempty"`
	HomeCorners *int      `json:"home_corners,omitempty"`
	AwayCorners *int      `json:"away_corners,omitempty"`
	HomeShots   *int      `json:"home_shots,omitempty"`
	AwayShots   *int      `json:"away_shots,omitempty"`
}

func (m Match) HomeKey() string { return NormalizeTeam(m.HomeTeam) }
func (m Match) AwayKey() string { return NormalizeTeam(m.AwayTeam) }
func (m Match) Margin() int {
	if m.HomeGoals >= m.AwayGoals {
		return m.HomeGoals - m.AwayGoals
	}
	return m.AwayGoals - m.HomeGoals
}

type Player struct {
	ID          int    `json:"id"`
	Name        string `json:"name"`
	Age         int    `json:"age,omitempty"`
	Nationality string `json:"nationality,omitempty"`
	Overall     int    `json:"overall,omitempty"`
	Potential   int    `json:"potential,omitempty"`
	Club        string `json:"club,omitempty"`
	Position    string `json:"position,omitempty"`
	Jersey      int    `json:"jersey_number,omitempty"`
	Height      string `json:"height,omitempty"`
	Weight      string `json:"weight,omitempty"`
}

type Store struct {
	Matches []Match
	Players []Player
	// fileCounts: basename -> rows loaded (0 if missing)
	FileCounts map[string]int
}

func parseDate(s string) (time.Time, bool) {
	s = strings.TrimSpace(s)
	for _, layout := range []string{"2006-01-02 15:04:05", "2006-01-02", "02/01/2006", "2006/01/02", "02-01-2006"} {
		if t, err := time.Parse(layout, s); err == nil {
			return t, true
		}
	}
	return time.Time{}, false
}

func parseGoal(s string) int {
	s = strings.TrimSpace(s)
	if s == "" || strings.EqualFold(s, "NA") {
		return 0
	}
	if n, err := strconv.Atoi(s); err == nil {
		return n
	}
	if f, err := strconv.ParseFloat(s, 64); err == nil {
		return int(f)
	}
	return 0
}

func parseInt(s string) int {
	if n, err := strconv.Atoi(strings.TrimSpace(s)); err == nil {
		return n
	}
	return 0
}

func readCSV(path string) ([]map[string]string, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1
	r.LazyQuotes = true
	r.TrimLeadingSpace = true
	records, err := r.ReadAll()
	if err != nil {
		return nil, err
	}
	if len(records) == 0 {
		return nil, nil
	}
	header := records[0]
	for i := range header {
		header[i] = strings.TrimSpace(strings.TrimPrefix(header[i], "\ufeff"))
	}
	var out []map[string]string
	for _, rec := range records[1:] {
		if len(rec) == 0 {
			continue
		}
		// Skip fully empty rows.
		empty := true
		for _, v := range rec {
			if strings.TrimSpace(v) != "" {
				empty = false
				break
			}
		}
		if empty {
			continue
		}
		m := make(map[string]string, len(header))
		for i, h := range header {
			if i < len(rec) {
				m[h] = rec[i]
			}
		}
		out = append(out, m)
	}
	return out, nil
}

func intPtrFromFloat(s string) *int {
	s = strings.TrimSpace(s)
	if s == "" {
		return nil
	}
	f, err := strconv.ParseFloat(s, 64)
	if err != nil {
		return nil
	}
	v := int(f)
	return &v
}

// LoadStore loads all six CSVs from dir. Missing files are recorded with a
// count of 0 and do not abort loading of the rest.
func LoadStore(dir string) (*Store, error) {
	st := &Store{FileCounts: map[string]int{}}
	loaders := []struct {
		file string
		fn   func(*Store, []map[string]string, string) error
	}{
		{"Brasileirao_Matches.csv", loadBrasileirao},
		{"Brazilian_Cup_Matches.csv", loadBrazilianCup},
		{"Libertadores_Matches.csv", loadLibertadores},
		{"BR-Football-Dataset.csv", loadBRFootball},
		{"novo_campeonato_brasileiro.csv", loadNovoBrasileiro},
		{"fifa_data.csv", loadFIFA},
	}
	var errs []string
	for _, l := range loaders {
		path := filepath.Join(dir, l.file)
		rows, err := readCSV(path)
		if err != nil {
			if os.IsNotExist(err) {
				st.FileCounts[l.file] = 0
				continue
			}
			errs = append(errs, fmt.Sprintf("%s: %v", l.file, err))
			continue
		}
		before := len(st.Matches) + len(st.Players)
		if err := l.fn(st, rows, l.file); err != nil {
			errs = append(errs, fmt.Sprintf("%s: %v", l.file, err))
			continue
		}
		st.FileCounts[l.file] = len(st.Matches) + len(st.Players) - before
	}
	if len(st.Matches) == 0 && len(st.Players) == 0 && len(errs) > 0 {
		return nil, fmt.Errorf("no data loaded: %s", strings.Join(errs, "; "))
	}
	return st, nil
}

func addMatch(st *Store, m Match) {
	if m.Date.IsZero() {
		return
	}
	if m.HomeTeam == "" || m.AwayTeam == "" {
		return
	}
	if m.Season == 0 {
		m.Season = m.Date.Year()
	}
	st.Matches = append(st.Matches, m)
}
