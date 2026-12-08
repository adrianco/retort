package store

import (
	"encoding/csv"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

// Store holds the loaded datasets. After Load it is read-only, which
// makes it safe for concurrent queries.
type Store struct {
	Dir      string
	Matches  []Match
	Players  []Player
	Datasets []DatasetInfo

	displays map[TeamRef]string // canonical key -> most informative raw name
}

// fileSpec ties a CSV file to its dataset identity.
type fileSpec struct {
	file  string
	id    string
	notes string
}

// matchFiles are loaded in this order; earlier entries win the display
// name for a club (the "Palmeiras-SP" style is the most informative).
var matchFiles = []fileSpec{
	{file: "Brasileirao_Matches.csv", id: DatasetBrasileirao,
		notes: "Brasileirão Série A 2012-2022; team names carry -UF suffixes; some rows have NA scores."},
	{file: "Brazilian_Cup_Matches.csv", id: DatasetCopaDoBrasil,
		notes: "Copa do Brasil 2012-2021; rounds are numbered 1-8 (round 8 = final, two legs); some rows have NA scores."},
	{file: "Libertadores_Matches.csv", id: DatasetLibertadores,
		notes: "Copa Libertadores 2013-2022 including non-Brazilian clubs; stage column; two rows have NA scores."},
	{file: "BR-Football-Dataset.csv", id: DatasetBRFootball,
		notes: "Extended statistics (corners, shots, attacks) for Série A/B/C and Copa do Brasil 2014-2023; goals are floats."},
	{file: "novo_campeonato_brasileiro.csv", id: DatasetHistorico,
		notes: "Campeonato Brasileiro 2003-2019 with stadium and state columns; dates are DD/MM/YYYY."},
}

const fifaFile = "fifa_data.csv"

// Load reads every dataset from dir. All six CSV files must be present;
// individual malformed rows are skipped and counted in DatasetInfo.
// SkippedRows.
func Load(dir string) (*Store, error) {
	s := &Store{Dir: dir, displays: map[TeamRef]string{}}

	// Verify all required files exist before loading anything.
	var missing []string
	for _, spec := range matchFiles {
		if _, err := os.Stat(filepath.Join(dir, spec.file)); err != nil {
			missing = append(missing, spec.file)
		}
	}
	if _, err := os.Stat(filepath.Join(dir, fifaFile)); err != nil {
		missing = append(missing, fifaFile)
	}
	if len(missing) > 0 {
		return nil, fmt.Errorf("missing dataset file(s) in %s: %s", dir, strings.Join(missing, ", "))
	}

	for _, spec := range matchFiles {
		n, skipped, err := s.loadMatchFile(filepath.Join(dir, spec.file), spec)
		if err != nil {
			return nil, err
		}
		info := DatasetInfo{ID: spec.id, File: spec.file, Notes: spec.notes,
			Matches: n, SkippedRows: skipped}
		info.Competition = competitionLabel(s.Matches, spec.id)
		info.Seasons = seasonsOf(s.Matches, spec.id)
		s.Datasets = append(s.Datasets, info)
	}

	players, err := loadFifa(filepath.Join(dir, fifaFile))
	if err != nil {
		return nil, err
	}
	s.Players = players
	s.Datasets = append(s.Datasets, DatasetInfo{
		ID: DatasetFifa, File: fifaFile, Competition: "(players)",
		Matches: len(players),
		Notes:   "FIFA 19 player database; mostly European clubs plus a handful of Brazilian ones (no Flamengo/Palmeiras).",
	})
	return s, nil
}

// competitionLabel derives the dataset's competition description from the
// loaded matches (the BR-Football file mixes several tournaments).
func competitionLabel(matches []Match, id string) string {
	seen := map[string]bool{}
	var out []string
	for _, m := range matches {
		if m.Dataset != id || seen[m.Competition] {
			continue
		}
		seen[m.Competition] = true
		out = append(out, m.Competition)
	}
	sort.Strings(out)
	return strings.Join(out, ", ")
}

func seasonsOf(matches []Match, id string) []int {
	seen := map[int]bool{}
	var out []int
	for _, m := range matches {
		if m.Dataset != id || m.Season == 0 || seen[m.Season] {
			continue
		}
		seen[m.Season] = true
		out = append(out, m.Season)
	}
	sort.Ints(out)
	return out
}

// table is a CSV file with a column index for name-based field access.
// It owns the underlying file; callers must Close it.
type table struct {
	index map[string]int
	file  io.Closer
}

// Close releases the underlying file.
func (t *table) Close() error { return t.file.Close() }

func openTable(path string) (*table, *csv.Reader, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, nil, err
	}
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1 // tolerate ragged rows; validated per row below
	header, err := r.Read()
	if err != nil {
		f.Close()
		return nil, nil, fmt.Errorf("%s: reading header: %w", filepath.Base(path), err)
	}
	// Strip a UTF-8 BOM from the first header cell (fifa_data.csv has one).
	if len(header) > 0 {
		header[0] = strings.TrimPrefix(header[0], "\ufeff")
	}
	idx := make(map[string]int, len(header))
	for i, h := range header {
		idx[strings.TrimSpace(h)] = i
	}
	return &table{index: idx, file: f}, r, nil
}

// col returns the column index for a name, or -1.
func (t *table) col(name string) int {
	if i, ok := t.index[name]; ok {
		return i
	}
	return -1
}

// field safely extracts a column value from a row.
func field(row []string, i int) string {
	if i < 0 || i >= len(row) {
		return ""
	}
	return strings.TrimSpace(row[i])
}

// requireCol fails loudly when an expected column is missing.
func (t *table) requireCol(path, name string) int {
	i := t.col(name)
	if i < 0 {
		panic("store: missing column " + name + " in " + path)
	}
	return i
}

func (s *Store) addMatch(m Match) {
	if _, ok := s.displays[m.Home]; !ok {
		s.displays[m.Home] = strings.TrimSpace(m.HomeTeam)
	}
	if _, ok := s.displays[m.Away]; !ok {
		s.displays[m.Away] = strings.TrimSpace(m.AwayTeam)
	}
	s.Matches = append(s.Matches, m)
}

func (s *Store) loadMatchFile(path string, spec fileSpec) (loaded, skipped int, err error) {
	t, r, err := openTable(path)
	if err != nil {
		return 0, 0, err
	}
	defer t.Close()
	base := filepath.Base(path)

	switch spec.id {
	case DatasetBrasileirao:
		loaded, skipped, err = s.loadBrasileirao(t, r, base)
	case DatasetCopaDoBrasil:
		loaded, skipped, err = s.loadCopaDoBrasil(t, r, base)
	case DatasetLibertadores:
		loaded, skipped, err = s.loadLibertadores(t, r, base)
	case DatasetBRFootball:
		loaded, skipped, err = s.loadBRFootball(t, r, base)
	case DatasetHistorico:
		loaded, skipped, err = s.loadHistorico(t, r, base)
	default:
		err = fmt.Errorf("no loader for dataset %q", spec.id)
	}
	if err != nil {
		return 0, 0, fmt.Errorf("%s: %w", base, err)
	}
	return loaded, skipped, nil
}

// loadRows reads rows until EOF, invoking fn for each. Rows that fail to
// parse (CSV errors or fn returning an error) are skipped and counted.
func loadRows(r *csv.Reader, fn func(row []string) error) (loaded, skipped int, err error) {
	for {
		row, rerr := r.Read()
		if rerr == io.EOF {
			return loaded, skipped, nil
		}
		if rerr != nil {
			skipped++
			continue
		}
		if aerr := fn(row); aerr != nil {
			skipped++
		} else {
			loaded++
		}
	}
}

func (s *Store) loadBrasileirao(t *table, r *csv.Reader, base string) (int, int, error) {
	cDT := t.requireCol(base, "datetime")
	cHT := t.requireCol(base, "home_team")
	cHS := t.requireCol(base, "home_team_state")
	cAT := t.requireCol(base, "away_team")
	cAS := t.requireCol(base, "away_team_state")
	cHG := t.requireCol(base, "home_goal")
	cAG := t.requireCol(base, "away_goal")
	cS := t.requireCol(base, "season")
	cR := t.requireCol(base, "round")

	return loadRows(r, func(row []string) error {
		dt := field(row, cDT)
		date, _ := ParseDate(dt)
		m := Match{
			Dataset:     DatasetBrasileirao,
			SourceFile:  base,
			Competition: CompBrasileirao,
			Date:        date,
			DateTime:    dt,
			Season:      parseSeason(field(row, cS)),
			Round:       field(row, cR),
			HomeTeam:    field(row, cHT),
			AwayTeam:    field(row, cAT),
			HomeGoals:   parseScore(field(row, cHG)),
			AwayGoals:   parseScore(field(row, cAG)),
			HomeState:   field(row, cHS),
			AwayState:   field(row, cAS),
		}
		m.Home = NormalizeTeamWithState(m.HomeTeam, m.HomeState)
		m.Away = NormalizeTeamWithState(m.AwayTeam, m.AwayState)
		if m.HomeTeam == "" || m.AwayTeam == "" {
			return fmt.Errorf("empty team")
		}
		s.addMatch(m)
		return nil
	})
}

func (s *Store) loadCopaDoBrasil(t *table, r *csv.Reader, base string) (int, int, error) {
	cR := t.requireCol(base, "round")
	cDT := t.requireCol(base, "datetime")
	cHT := t.requireCol(base, "home_team")
	cAT := t.requireCol(base, "away_team")
	cHG := t.requireCol(base, "home_goal")
	cAG := t.requireCol(base, "away_goal")
	cS := t.requireCol(base, "season")

	return loadRows(r, func(row []string) error {
		dt := field(row, cDT)
		date, _ := ParseDate(dt)
		m := Match{
			Dataset:     DatasetCopaDoBrasil,
			SourceFile:  base,
			Competition: CompCopaDoBrasil,
			Date:        date,
			DateTime:    dt,
			Round:       field(row, cR),
			Season:      parseSeason(field(row, cS)),
			HomeTeam:    field(row, cHT),
			AwayTeam:    field(row, cAT),
			HomeGoals:   parseScore(field(row, cHG)),
			AwayGoals:   parseScore(field(row, cAG)),
		}
		m.Home = NormalizeTeamWithState(m.HomeTeam, "")
		m.Away = NormalizeTeamWithState(m.AwayTeam, "")
		if m.HomeTeam == "" || m.AwayTeam == "" {
			return fmt.Errorf("empty team")
		}
		s.addMatch(m)
		return nil
	})
}

func (s *Store) loadLibertadores(t *table, r *csv.Reader, base string) (int, int, error) {
	cDT := t.requireCol(base, "datetime")
	cHT := t.requireCol(base, "home_team")
	cAT := t.requireCol(base, "away_team")
	cHG := t.requireCol(base, "home_goal")
	cAG := t.requireCol(base, "away_goal")
	cS := t.requireCol(base, "season")
	cSt := t.requireCol(base, "stage")

	return loadRows(r, func(row []string) error {
		dt := field(row, cDT)
		date, _ := ParseDate(dt)
		m := Match{
			Dataset:     DatasetLibertadores,
			SourceFile:  base,
			Competition: CompLibertadores,
			Date:        date,
			DateTime:    dt,
			Season:      parseSeason(field(row, cS)),
			Stage:       field(row, cSt),
			HomeTeam:    field(row, cHT),
			AwayTeam:    field(row, cAT),
			HomeGoals:   parseScore(field(row, cHG)),
			AwayGoals:   parseScore(field(row, cAG)),
		}
		m.Home = NormalizeTeamWithState(m.HomeTeam, "")
		m.Away = NormalizeTeamWithState(m.AwayTeam, "")
		if m.HomeTeam == "" || m.AwayTeam == "" {
			return fmt.Errorf("empty team")
		}
		s.addMatch(m)
		return nil
	})
}

func (s *Store) loadBRFootball(t *table, r *csv.Reader, base string) (int, int, error) {
	cTour := t.requireCol(base, "tournament")
	cHome := t.requireCol(base, "home")
	cAway := t.requireCol(base, "away")
	cHG := t.requireCol(base, "home_goal")
	cAG := t.requireCol(base, "away_goal")
	cDate := t.requireCol(base, "date")
	cTime := t.requireCol(base, "time")
	cHTres := t.requireCol(base, "ht_result")
	cATres := t.requireCol(base, "at_result")
	cHC := t.col("home_corner")
	cAC := t.col("away_corner")
	cTC := t.col("total_corners")
	cHS := t.col("home_shots")
	cAS := t.col("away_shots")
	cHA := t.col("home_attack")
	cAA := t.col("away_attack")

	return loadRows(r, func(row []string) error {
		tour := field(row, cTour)
		date := field(row, cDate)
		iso, _ := ParseDate(date)
		tm := field(row, cTime)
		dt := date
		if tm != "" {
			dt = date + " " + tm
		}
		m := Match{
			Dataset:     DatasetBRFootball,
			SourceFile:  base,
			Competition: competitionForTournament(tour),
			Date:        iso,
			DateTime:    dt,
			Season:      parseSeason(iso[:4]),
			HomeTeam:    field(row, cHome),
			AwayTeam:    field(row, cAway),
			HomeGoals:   parseScore(field(row, cHG)),
			AwayGoals:   parseScore(field(row, cAG)),
		}
		m.Home = NormalizeTeamWithState(m.HomeTeam, "")
		m.Away = NormalizeTeamWithState(m.AwayTeam, "")
		if m.HomeTeam == "" || m.AwayTeam == "" {
			return fmt.Errorf("empty team")
		}
		extras := &MatchExtras{
			HomeCorners:  parseScore(field(row, cHC)),
			AwayCorners:  parseScore(field(row, cAC)),
			TotalCorners: parseScore(field(row, cTC)),
			HomeShots:    parseScore(field(row, cHS)),
			AwayShots:    parseScore(field(row, cAS)),
			HomeAttacks:  parseScore(field(row, cHA)),
			AwayAttacks:  parseScore(field(row, cAA)),
			HTResult:     field(row, cHTres),
			ATResult:     field(row, cATres),
		}
		m.Extras = extras
		s.addMatch(m)
		return nil
	})
}

func competitionForTournament(tour string) string {
	switch foldLower(tour) {
	case "serie a":
		return CompBrasileirao
	case "serie b":
		return CompSerieB
	case "serie c":
		return CompSerieC
	case "copa do brasil":
		return CompCopaDoBrasil
	default:
		if tour == "" {
			return "Unknown"
		}
		return tour
	}
}

func (s *Store) loadHistorico(t *table, r *csv.Reader, base string) (int, int, error) {
	cID := t.col("ID")
	cData := t.requireCol(base, "Data")
	cAno := t.requireCol(base, "Ano")
	cRod := t.requireCol(base, "Rodada")
	cHome := t.requireCol(base, "Equipe_mandante")
	cAway := t.requireCol(base, "Equipe_visitante")
	cHG := t.requireCol(base, "Gols_mandante")
	cAG := t.requireCol(base, "Gols_visitante")
	cHUF := t.col("Mandante_UF")
	cAUF := t.col("Visitante_UF")
	cArena := t.col("Arena")

	return loadRows(r, func(row []string) error {
		raw := field(row, cData)
		date, _ := ParseDate(raw)
		m := Match{
			Dataset:     DatasetHistorico,
			SourceFile:  base,
			Competition: CompHistorico,
			Date:        date,
			DateTime:    raw,
			Season:      parseSeason(field(row, cAno)),
			Round:       field(row, cRod),
			HomeTeam:    field(row, cHome),
			AwayTeam:    field(row, cAway),
			HomeGoals:   parseScore(field(row, cHG)),
			AwayGoals:   parseScore(field(row, cAG)),
			HomeState:   field(row, cHUF),
			AwayState:   field(row, cAUF),
			Venue:       field(row, cArena),
		}
		_ = cID
		m.Home = NormalizeTeamWithState(m.HomeTeam, m.HomeState)
		m.Away = NormalizeTeamWithState(m.AwayTeam, m.AwayState)
		if m.HomeTeam == "" || m.AwayTeam == "" {
			return fmt.Errorf("empty team")
		}
		s.addMatch(m)
		return nil
	})
}

func loadFifa(path string) ([]Player, error) {
	t, r, err := openTable(path)
	if err != nil {
		return nil, err
	}
	defer t.Close()
	base := filepath.Base(path)

	cName := t.requireCol(base, "Name")
	cAge := t.col("Age")
	cNat := t.col("Nationality")
	cOvr := t.col("Overall")
	cPot := t.col("Potential")
	cClub := t.col("Club")
	cPos := t.col("Position")
	cJersey := t.col("Jersey Number")
	cHeight := t.col("Height")
	cWeight := t.col("Weight")
	cFoot := t.col("Preferred Foot")
	cValue := t.col("Value")
	cWage := t.col("Wage")
	cCross := t.col("Crossing")
	cFin := t.col("Finishing")
	cDrib := t.col("Dribbling")
	cHead := t.col("HeadingAccuracy")
	cPass := t.col("ShortPassing")

	players := make([]Player, 0, 1024)
	_, _, err = loadRows(r, func(row []string) error {
		name := field(row, cName)
		if name == "" {
			return fmt.Errorf("empty name")
		}
		p := Player{
			ID:              field(row, t.col("ID")),
			Name:            name,
			Age:             atoiOr0(field(row, cAge)),
			Nationality:     field(row, cNat),
			Overall:         atoiOr0(field(row, cOvr)),
			Potential:       atoiOr0(field(row, cPot)),
			Club:            field(row, cClub),
			Position:        field(row, cPos),
			JerseyNumber:    field(row, cJersey),
			Height:          field(row, cHeight),
			Weight:          field(row, cWeight),
			PreferredFoot:   field(row, cFoot),
			Value:           field(row, cValue),
			Wage:            field(row, cWage),
			Crossing:        atoiOr0(field(row, cCross)),
			Finishing:       atoiOr0(field(row, cFin)),
			Dribbling:       atoiOr0(field(row, cDrib)),
			HeadingAccuracy: atoiOr0(field(row, cHead)),
			ShortPassing:    atoiOr0(field(row, cPass)),
		}
		players = append(players, p)
		return nil
	})
	if err != nil {
		return nil, err
	}
	return players, nil
}

func atoiOr0(s string) int {
	n, err := strconv.Atoi(strings.TrimSpace(s))
	if err != nil {
		return 0
	}
	return n
}

// DisplayName returns the most informative raw name seen for a club key.
func (s *Store) DisplayName(ref TeamRef) string {
	if d, ok := s.displays[ref]; ok && d != "" {
		return d
	}
	return ref.String()
}
