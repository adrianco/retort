package dataset

import (
	"brazilian-soccer-mcp/internal/normalize"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

// requiredColumns maps each file to the columns the loader must find.
var requiredColumns = map[string][]string{
	"Brasileirao_Matches.csv":        {"datetime", "home_team", "away_team", "home_goal", "away_goal", "season"},
	"novo_campeonato_brasileiro.csv": {"Data", "Ano", "Equipe_mandante", "Equipe_visitante", "Gols_mandante", "Gols_visitante"},
	"Brazilian_Cup_Matches.csv":      {"datetime", "home_team", "away_team", "home_goal", "away_goal", "season"},
	"Libertadores_Matches.csv":       {"datetime", "home_team", "away_team", "home_goal", "away_goal", "season"},
	"BR-Football-Dataset.csv":        {"tournament", "home", "away", "home_goal", "away_goal", "date"},
	"fifa_data.csv":                  {"ID", "Name", "Nationality", "Overall", "Club"},
}

// fifaSkillColumns are the numeric skill ratings kept from the FIFA file.
var fifaSkillColumns = []string{
	"Crossing", "Finishing", "HeadingAccuracy", "ShortPassing", "Volleys",
	"Dribbling", "Curve", "FKAccuracy", "LongPassing", "BallControl",
	"Acceleration", "SprintSpeed", "Agility", "Reactions", "Balance",
	"ShotPower", "Jumping", "Stamina", "Strength", "LongShots",
	"Aggression", "Interceptions", "Positioning", "Vision", "Penalties",
	"Composure", "Marking", "StandingTackle", "SlidingTackle",
	"GKDiving", "GKHandling", "GKKicking", "GKPositioning", "GKReflexes",
}

// LoadAll reads every CSV in dir and returns the indexed Dataset. It fails
// only when a file is missing or lacks required columns; individual bad rows
// are skipped and reported as warnings.
//
// Load order matters for deduplication: primary sources (the dedicated
// datasets) are read before secondary ones (the extended dataset), so when
// the same fixture is recorded twice the primary record wins.
func LoadAll(dir string) (*Dataset, error) {
	ds := &Dataset{
		Teams:                map[string]*TeamInfo{},
		ByCompetitionSeason:  map[string][]int{},
		ByTeam:               map[string][]int{},
		PlayersByNameKey:     map[string][]int{},
		PlayersByClubKey:     map[string][]int{},
		PlayersByNationality: map[string][]int{},
		Competitions:         map[string]*CompetitionInfo{},
	}

	type loader struct {
		file string
		fn   func(string) error
	}
	loaders := []loader{
		{"Brasileirao_Matches.csv", ds.loadBrasileirao},
		{"novo_campeonato_brasileiro.csv", ds.loadNovoBrasileiro},
		{"Brazilian_Cup_Matches.csv", ds.loadCup},
		{"BR-Football-Dataset.csv", ds.loadExtended},
		{"Libertadores_Matches.csv", ds.loadLibertadores},
		{"fifa_data.csv", ds.loadFIFA},
	}

	for _, l := range loaders {
		path := filepath.Join(dir, l.file)
		if _, err := os.Stat(path); err != nil {
			return nil, fmt.Errorf("dataset: required file %s not found: %w", path, err)
		}
		if err := l.fn(path); err != nil {
			return nil, err
		}
	}

	ds.deduplicate()
	ds.buildIndexes()
	ds.finalizeCompetitions()
	return ds, nil
}

// csvFile is a parsed CSV with a header-to-column-index map.
type csvFile struct {
	header []string
	index  map[string]int
	rows   [][]string
	report FileReport
}

func openCSV(path string, required []string) (*csvFile, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("read %s: %w", path, err)
	}
	// Strip UTF-8 BOM if present (fifa_data.csv has one).
	text := strings.TrimPrefix(string(data), "\ufeff")

	rows, err := parseCSVLines(text)
	if err != nil {
		return nil, fmt.Errorf("parse %s: %w", path, err)
	}
	if len(rows) == 0 {
		return nil, fmt.Errorf("%s: file is empty", path)
	}
	cf := &csvFile{
		header: rows[0],
		index:  map[string]int{},
		report: FileReport{Path: filepath.Base(path)},
	}
	for i, h := range cf.header {
		cf.index[strings.TrimSpace(h)] = i
	}
	for _, col := range required {
		if _, ok := cf.index[col]; !ok {
			return nil, fmt.Errorf("%s: missing required column %q (header: %v)", path, col, cf.header)
		}
	}
	cf.rows = rows[1:]
	cf.report.RowsRead = len(cf.rows)
	return cf, nil
}

// parseCSVLines is a small RFC4180-style CSV parser (quoted fields, embedded
// commas, CRLF tolerance) sufficient for the datasets.
func parseCSVLines(text string) ([][]string, error) {
	var rows [][]string
	var field strings.Builder
	var row []string
	inQuotes := false
	runes := []rune(text)

	flushField := func() {
		row = append(row, field.String())
		field.Reset()
	}
	flushRow := func() {
		flushField()
		if len(row) > 1 || (len(row) == 1 && strings.TrimSpace(row[0]) != "") {
			rows = append(rows, row)
		}
		row = nil
	}

	for i := 0; i < len(runes); i++ {
		r := runes[i]
		if inQuotes {
			if r == '"' {
				if i+1 < len(runes) && runes[i+1] == '"' {
					field.WriteRune('"')
					i++
					continue
				}
				inQuotes = false
				continue
			}
			field.WriteRune(r)
			continue
		}
		switch r {
		case '"':
			inQuotes = true
		case ',':
			flushField()
		case '\r':
			// skip; \n terminates the row
		case '\n':
			flushRow()
		default:
			field.WriteRune(r)
		}
	}
	if field.Len() > 0 || len(row) > 0 {
		flushRow()
	}
	if inQuotes {
		return nil, fmt.Errorf("unterminated quoted field")
	}
	return rows, nil
}

// get returns the value of the named column for a row, or "" when absent.
func (cf *csvFile) get(row []string, col string) string {
	i, ok := cf.index[col]
	if !ok || i >= len(row) {
		return ""
	}
	return strings.TrimSpace(row[i])
}

func (cf *csvFile) warn(format string, args ...any) {
	if len(cf.report.Warnings) < 5 {
		cf.report.Warnings = append(cf.report.Warnings, fmt.Sprintf(format, args...))
	}
}

// addMatch appends a match and updates the team index. It returns false
// (and skips the row) when both sides normalize to the same club: the raw
// data contains artifact rows like "America-MG vs Atletico-MG" (the same
// club under two names) and literal "Bragantino - PA vs Bragantino - PA",
// which are not valid fixtures and would corrupt standings.
func (ds *Dataset) addMatch(m Match) bool {
	if m.HomeKey == m.AwayKey {
		ds.selfMatchesSkipped++
		if ds.selfMatchesSkipped <= 5 {
			ds.addWarning("%s: skipped self-match artifact row (%s vs %s, %s %s)", m.Source, m.HomeTeam, m.AwayTeam, m.DateRaw, datasetLabel(m))
		}
		return false
	}
	m.ID = len(ds.Matches)
	ds.Matches = append(ds.Matches, m)
	for _, key := range []string{m.HomeKey, m.AwayKey} {
		if key == "" {
			continue
		}
		t := ds.Teams[key]
		if t == nil {
			t = &TeamInfo{Key: key, Display: normalize.DisplayFor(key), Competitions: map[string]int{}}
			ds.Teams[key] = t
		}
		t.Matches++
		t.Competitions[m.Competition]++
		if !m.Date.IsZero() {
			if t.FirstSeen.IsZero() || m.Date.Before(t.FirstSeen) {
				t.FirstSeen = m.Date
			}
			if m.Date.After(t.LastSeen) {
				t.LastSeen = m.Date
			}
		}
	}
	return true
}

func datasetLabel(m Match) string {
	if m.Competition != "" {
		return CompetitionDisplay[m.Competition]
	}
	return m.Competition
}

func (ds *Dataset) addWarning(format string, args ...any) {
	if len(ds.Warnings) < 20 {
		ds.Warnings = append(ds.Warnings, fmt.Sprintf(format, args...))
	}
}

// loadBrasileirao reads Brasileirao_Matches.csv (Serie A, 2012-2022).
func (ds *Dataset) loadBrasileirao(path string) error {
	cf, err := openCSV(path, requiredColumns["Brasileirao_Matches.csv"])
	if err != nil {
		return err
	}
	for _, row := range cf.rows {
		hk, _ := normalize.NormalizeTeamKey(cf.get(row, "home_team"))
		ak, _ := normalize.NormalizeTeamKey(cf.get(row, "away_team"))
		if hk == "" || ak == "" {
			cf.warn("row with empty team name skipped")
			cf.report.RowsSkipped++
			continue
		}
		hg, okH := normalize.ParseGoals(cf.get(row, "home_goal"))
		ag, okA := normalize.ParseGoals(cf.get(row, "away_goal"))
		if !okH || !okA {
			cf.warn("row with unparseable goals skipped: home=%q away=%q", cf.get(row, "home_goal"), cf.get(row, "away_goal"))
			cf.report.RowsSkipped++
			continue
		}
		dateRaw := cf.get(row, "datetime")
		date, ok := normalize.ParseDate(dateRaw)
		if !ok {
			cf.warn("unparseable datetime %q kept with unknown date", dateRaw)
		}
		if !ds.addMatch(Match{
			Source:      cf.report.Path,
			Competition: CompBrasileirao,
			Season:      normalize.ParseSeason(cf.get(row, "season")),
			Date:        date,
			DateRaw:     dateRaw,
			HomeTeam:    cf.get(row, "home_team"),
			AwayTeam:    cf.get(row, "away_team"),
			HomeKey:     hk,
			AwayKey:     ak,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Round:       cf.get(row, "round"),
		}) {
			cf.report.RowsSkipped++
			continue
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// withStateSuffix appends the state abbreviation to a team name when the
// name does not already carry it. The historical novo file keeps the UF in
// separate columns (Mandante_UF / Visitante_UF); appending it aligns keys
// such as "Vitoria" + "BA" with the "Vitoria-BA" spelling used by the other
// match files, which cross-file deduplication depends on.
func withStateSuffix(name, uf string) string {
	name = strings.TrimSpace(name)
	uf = strings.TrimSpace(uf)
	if name == "" || uf == "" {
		return name
	}
	if strings.Contains(strings.ToLower(name), strings.ToLower(uf)) {
		return name
	}
	return name + " " + uf
}

// loadNovoBrasileiro reads novo_campeonato_brasileiro.csv (Serie A 2003-2019,
// Brazilian date format, Portuguese column names).
func (ds *Dataset) loadNovoBrasileiro(path string) error {
	cf, err := openCSV(path, requiredColumns["novo_campeonato_brasileiro.csv"])
	if err != nil {
		return err
	}
	for _, row := range cf.rows {
		homeRaw := cf.get(row, "Equipe_mandante")
		awayRaw := cf.get(row, "Equipe_visitante")
		hk, _ := normalize.NormalizeTeamKey(withStateSuffix(homeRaw, cf.get(row, "Mandante_UF")))
		ak, _ := normalize.NormalizeTeamKey(withStateSuffix(awayRaw, cf.get(row, "Visitante_UF")))
		if hk == "" || ak == "" {
			cf.warn("row with empty team name skipped")
			cf.report.RowsSkipped++
			continue
		}
		hg, okH := normalize.ParseGoals(cf.get(row, "Gols_mandante"))
		ag, okA := normalize.ParseGoals(cf.get(row, "Gols_visitante"))
		if !okH || !okA {
			cf.warn("row with unparseable goals skipped: home=%q away=%q", cf.get(row, "Gols_mandante"), cf.get(row, "Gols_visitante"))
			cf.report.RowsSkipped++
			continue
		}
		dateRaw := cf.get(row, "Data")
		date, ok := normalize.ParseDate(dateRaw)
		if !ok {
			cf.warn("unparseable date %q kept with unknown date", dateRaw)
		}
		if !ds.addMatch(Match{
			Source:      cf.report.Path,
			Competition: CompBrasileirao,
			Season:      normalize.ParseSeason(cf.get(row, "Ano")),
			Date:        date,
			DateRaw:     dateRaw,
			HomeTeam:    cf.get(row, "Equipe_mandante"),
			AwayTeam:    cf.get(row, "Equipe_visitante"),
			HomeKey:     hk,
			AwayKey:     ak,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Round:       cf.get(row, "Rodada"),
			Stadium:     cf.get(row, "Arena"),
			Winner:      cf.get(row, "Vencedor"),
			ExternalID:  cf.get(row, "ID"),
		}) {
			cf.report.RowsSkipped++
			continue
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// loadCup reads Brazilian_Cup_Matches.csv (Copa do Brasil, 2012-2021).
func (ds *Dataset) loadCup(path string) error {
	cf, err := openCSV(path, requiredColumns["Brazilian_Cup_Matches.csv"])
	if err != nil {
		return err
	}
	for _, row := range cf.rows {
		hk, _ := normalize.NormalizeTeamKey(cf.get(row, "home_team"))
		ak, _ := normalize.NormalizeTeamKey(cf.get(row, "away_team"))
		if hk == "" || ak == "" {
			cf.warn("row with empty team name skipped")
			cf.report.RowsSkipped++
			continue
		}
		hg, okH := normalize.ParseGoals(cf.get(row, "home_goal"))
		ag, okA := normalize.ParseGoals(cf.get(row, "away_goal"))
		if !okH || !okA {
			cf.warn("row with unparseable goals skipped: home=%q away=%q", cf.get(row, "home_goal"), cf.get(row, "away_goal"))
			cf.report.RowsSkipped++
			continue
		}
		dateRaw := cf.get(row, "datetime")
		date, ok := normalize.ParseDate(dateRaw)
		if !ok {
			cf.warn("unparseable datetime %q kept with unknown date", dateRaw)
		}
		if !ds.addMatch(Match{
			Source:      cf.report.Path,
			Competition: CompCopaBrasil,
			Season:      normalize.ParseSeason(cf.get(row, "season")),
			Date:        date,
			DateRaw:     dateRaw,
			HomeTeam:    cf.get(row, "home_team"),
			AwayTeam:    cf.get(row, "away_team"),
			HomeKey:     hk,
			AwayKey:     ak,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Round:       cf.get(row, "round"),
		}) {
			cf.report.RowsSkipped++
			continue
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// loadLibertadores reads Libertadores_Matches.csv (Copa Libertadores).
func (ds *Dataset) loadLibertadores(path string) error {
	cf, err := openCSV(path, requiredColumns["Libertadores_Matches.csv"])
	if err != nil {
		return err
	}
	for _, row := range cf.rows {
		hk, _ := normalize.NormalizeTeamKey(cf.get(row, "home_team"))
		ak, _ := normalize.NormalizeTeamKey(cf.get(row, "away_team"))
		if hk == "" || ak == "" {
			cf.warn("row with empty team name skipped")
			cf.report.RowsSkipped++
			continue
		}
		hg, okH := normalize.ParseGoals(cf.get(row, "home_goal"))
		ag, okA := normalize.ParseGoals(cf.get(row, "away_goal"))
		if !okH || !okA {
			cf.warn("row with unparseable goals skipped: home=%q away=%q", cf.get(row, "home_goal"), cf.get(row, "away_goal"))
			cf.report.RowsSkipped++
			continue
		}
		dateRaw := cf.get(row, "datetime")
		date, ok := normalize.ParseDate(dateRaw)
		if !ok {
			cf.warn("unparseable datetime %q kept with unknown date", dateRaw)
		}
		if !ds.addMatch(Match{
			Source:      cf.report.Path,
			Competition: CompLibertadores,
			Season:      normalize.ParseSeason(cf.get(row, "season")),
			Date:        date,
			DateRaw:     dateRaw,
			HomeTeam:    cf.get(row, "home_team"),
			AwayTeam:    cf.get(row, "away_team"),
			HomeKey:     hk,
			AwayKey:     ak,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Stage:       cf.get(row, "stage"),
		}) {
			cf.report.RowsSkipped++
			continue
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// loadExtended reads BR-Football-Dataset.csv (2014-2023, tournaments:
// Serie A, Serie B, Serie C, Copa do Brasil; extra stats columns).
func (ds *Dataset) loadExtended(path string) error {
	cf, err := openCSV(path, requiredColumns["BR-Football-Dataset.csv"])
	if err != nil {
		return err
	}
	compFor := func(tournament string) string {
		switch strings.ToLower(strings.TrimSpace(tournament)) {
		case "serie a":
			return CompSerieA
		case "serie b":
			return CompSerieB
		case "serie c":
			return CompSerieC
		case "copa do brasil":
			return CompCopaBrasil
		default:
			return ""
		}
	}
	for _, row := range cf.rows {
		tournament := cf.get(row, "tournament")
		comp := compFor(tournament)
		if comp == "" {
			cf.warn("unknown tournament %q skipped", tournament)
			cf.report.RowsSkipped++
			continue
		}
		hk, _ := normalize.NormalizeTeamKey(cf.get(row, "home"))
		ak, _ := normalize.NormalizeTeamKey(cf.get(row, "away"))
		if hk == "" || ak == "" {
			cf.warn("row with empty team name skipped")
			cf.report.RowsSkipped++
			continue
		}
		hg, okH := normalize.ParseGoals(cf.get(row, "home_goal"))
		ag, okA := normalize.ParseGoals(cf.get(row, "away_goal"))
		if !okH || !okA {
			cf.warn("row with unparseable goals skipped: home=%q away=%q", cf.get(row, "home_goal"), cf.get(row, "away_goal"))
			cf.report.RowsSkipped++
			continue
		}
		dateRaw := cf.get(row, "date")
		date, ok := normalize.ParseDate(dateRaw)
		if !ok {
			cf.warn("unparseable date %q kept with unknown date", dateRaw)
		}
		season := 0
		if ok && !date.IsZero() {
			season = date.Year()
		}
		intField := func(col string) int {
			n, _ := normalize.ParseGoals(cf.get(row, col))
			return n
		}
		if !ds.addMatch(Match{
			Source:      cf.report.Path,
			Competition: comp,
			Season:      season,
			Date:        date,
			DateRaw:     dateRaw,
			HomeTeam:    cf.get(row, "home"),
			AwayTeam:    cf.get(row, "away"),
			HomeKey:     hk,
			AwayKey:     ak,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Tournament:  tournament,
			Extended: &ExtendedStats{
				Corners:      intField("home_corner") + intField("away_corner"),
				Shots:        intField("home_shots") + intField("away_shots"),
				Attacks:      intField("home_attack") + intField("away_attack"),
				TotalCorners: intField("total_corners"),
				HTResult:     cf.get(row, "ht_result"),
				ATResult:     cf.get(row, "at_result"),
				KickoffTime:  cf.get(row, "time"),
			},
		}) {
			cf.report.RowsSkipped++
			continue
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// loadFIFA reads fifa_data.csv (18k+ players).
func (ds *Dataset) loadFIFA(path string) error {
	cf, err := openCSV(path, requiredColumns["fifa_data.csv"])
	if err != nil {
		return err
	}
	for _, row := range cf.rows {
		name := cf.get(row, "Name")
		if name == "" {
			cf.warn("row without player name skipped")
			cf.report.RowsSkipped++
			continue
		}
		overall, _ := normalize.ParseInt(cf.get(row, "Overall"))
		potential, _ := normalize.ParseInt(cf.get(row, "Potential"))
		age, _ := normalize.ParseInt(cf.get(row, "Age"))
		clubRaw := cf.get(row, "Club")
		clubKey := ""
		if clubRaw != "" {
			clubKey, _ = normalize.NormalizeTeamKey(clubRaw)
		}
		skills := make(map[string]int, len(fifaSkillColumns))
		for _, col := range fifaSkillColumns {
			if v, ok := normalize.ParseInt(cf.get(row, col)); ok {
				skills[col] = v
			}
		}
		nat := cf.get(row, "Nationality")
		p := Player{
			ID:            cf.get(row, "ID"),
			Name:          name,
			NameKey:       normalize.FoldQuery(name),
			Age:           age,
			Nationality:   nat,
			Overall:       overall,
			Potential:     potential,
			Club:          clubRaw,
			ClubKey:       clubKey,
			Position:      cf.get(row, "Position"),
			JerseyNumber:  cf.get(row, "Jersey Number"),
			Height:        cf.get(row, "Height"),
			Weight:        cf.get(row, "Weight"),
			PreferredFoot: cf.get(row, "Preferred Foot"),
			WorkRate:      cf.get(row, "Work Rate"),
			Value:         cf.get(row, "Value"),
			Wage:          cf.get(row, "Wage"),
			ContractUntil: cf.get(row, "Contract Valid Until"),
			Skills:        skills,
		}
		idx := len(ds.Players)
		ds.Players = append(ds.Players, p)
		ds.PlayersByNameKey[p.NameKey] = append(ds.PlayersByNameKey[p.NameKey], idx)
		if p.ClubKey != "" {
			ds.PlayersByClubKey[p.ClubKey] = append(ds.PlayersByClubKey[p.ClubKey], idx)
		}
		if nat != "" {
			nk := normalize.FoldQuery(nat)
			ds.PlayersByNationality[nk] = append(ds.PlayersByNationality[nk], idx)
		}
		cf.report.RowsKept++
	}
	ds.Reports = append(ds.Reports, cf.report)
	return nil
}

// dedupFixtureKey identifies "the same fixture" across sources: same
// competition, same date, same canonical teams (home/away as recorded).
// Matches without a parseable date are never deduplicated.
type dedupFixtureKey struct {
	comp    string
	date    string // YYYY-MM-DD or "" when unknown
	homeKey string
	awayKey string
}

// dedupRoundKey is a secondary identity for the same fixture when two
// sources disagree on the recorded date: the two dedicated Serie A files
// carry one-day date noise for the same matches (verified: identical
// scores, rounds and pairings). Same competition season + round + ordered
// pairing can only be one fixture in a league or single-elimination cup, so
// it is safe to deduplicate on it when both records carry a round label.
type dedupRoundKey struct {
	comp    string
	season  int
	round   string
	homeKey string
	awayKey string
}

// deduplicate drops duplicate records of the same fixture within a
// competition. The earlier-loaded (primary) record is kept and the duplicate
// source is recorded in AlsoIn. Only the two competitions that are recorded
// in two files each are deduplicated; the extended dataset's league rows are
// a distinct competition family and are left untouched.
func (ds *Dataset) deduplicate() {
	seen := map[dedupFixtureKey]int{} // key -> index in kept
	seenRound := map[dedupRoundKey]int{}
	kept := make([]Match, 0, len(ds.Matches))
	removed := 0
	for _, m := range ds.Matches {
		if m.Competition != CompBrasileirao && m.Competition != CompCopaBrasil {
			kept = append(kept, m)
			continue
		}
		var key dedupFixtureKey
		if !m.Date.IsZero() {
			key.date = m.Date.Format("2006-01-02")
		}
		key.comp = m.Competition
		key.homeKey, key.awayKey = m.HomeKey, m.AwayKey
		if key.date == "" {
			kept = append(kept, m)
			continue
		}
		if prevID, ok := seen[key]; ok {
			// Record the duplicate source on the kept (primary) match.
			kept[prevID].AlsoIn = append(kept[prevID].AlsoIn, m.Source)
			removed++
			continue
		}
		var rkey dedupRoundKey
		hasRound := m.Round != "" && m.Season > 0
		if hasRound {
			rkey = dedupRoundKey{comp: m.Competition, season: m.Season, round: m.Round, homeKey: m.HomeKey, awayKey: m.AwayKey}
			if prevID, ok := seenRound[rkey]; ok {
				kept[prevID].AlsoIn = append(kept[prevID].AlsoIn, m.Source)
				removed++
				continue
			}
		}
		seen[key] = len(kept)
		if hasRound {
			seenRound[rkey] = len(kept)
		}
		kept = append(kept, m)
	}
	ds.dedupRemoved = removed
	// Re-index IDs after compaction.
	ds.Matches = kept
	for i := range ds.Matches {
		ds.Matches[i].ID = i
	}
	// Team indices were built pre-dedup; rebuild counts.
	ds.Teams = map[string]*TeamInfo{}
	for _, m := range ds.Matches {
		for _, key := range []string{m.HomeKey, m.AwayKey} {
			if key == "" {
				continue
			}
			t := ds.Teams[key]
			if t == nil {
				t = &TeamInfo{Key: key, Display: normalize.DisplayFor(key), Competitions: map[string]int{}}
				ds.Teams[key] = t
			}
			t.Matches++
			t.Competitions[m.Competition]++
			if !m.Date.IsZero() {
				if t.FirstSeen.IsZero() || m.Date.Before(t.FirstSeen) {
					t.FirstSeen = m.Date
				}
				if m.Date.After(t.LastSeen) {
					t.LastSeen = m.Date
				}
			}
		}
	}
}

// buildIndexes fills the query indexes over the deduplicated match list.
func (ds *Dataset) buildIndexes() {
	for _, m := range ds.Matches {
		sk := SeasonKey(m.Competition, m.Season)
		ds.ByCompetitionSeason[sk] = append(ds.ByCompetitionSeason[sk], m.ID)
		ds.ByTeam[m.HomeKey] = append(ds.ByTeam[m.HomeKey], m.ID)
		if m.AwayKey != m.HomeKey {
			ds.ByTeam[m.AwayKey] = append(ds.ByTeam[m.AwayKey], m.ID)
		}
	}
}

// finalizeCompetitions summarizes each competition across sources and
// seasons.
func (ds *Dataset) finalizeCompetitions() {
	for _, m := range ds.Matches {
		c := ds.Competitions[m.Competition]
		if c == nil {
			c = &CompetitionInfo{
				ID:       m.Competition,
				Display:  CompetitionDisplay[m.Competition],
				IsLeague: IsLeagueFormat(m.Competition),
			}
			ds.Competitions[m.Competition] = c
		}
		c.Matches++
		if !containsString(c.Sources, m.Source) {
			c.Sources = append(c.Sources, m.Source)
		}
		if m.Season > 0 && !containsInt(c.Seasons, m.Season) {
			c.Seasons = append(c.Seasons, m.Season)
		}
		if !m.Date.IsZero() {
			if c.FirstDate.IsZero() || m.Date.Before(c.FirstDate) {
				c.FirstDate = m.Date
			}
			if m.Date.After(c.LastDate) {
				c.LastDate = m.Date
			}
		}
	}
	for _, c := range ds.Competitions {
		sort.Ints(c.Seasons)
		sort.Strings(c.Sources)
	}
}

func containsString(ss []string, s string) bool {
	for _, x := range ss {
		if x == s {
			return true
		}
	}
	return false
}

func containsInt(ss []int, n int) bool {
	for _, x := range ss {
		if x == n {
			return true
		}
	}
	return false
}

// MatchCountByCompetitionSeason is a helper used by tests and the query layer.
func (ds *Dataset) MatchCountByCompetitionSeason(compID string, season int) int {
	return len(ds.ByCompetitionSeason[SeasonKey(compID, season)])
}

// SeasonLabel renders a season as a string ("2019", or "unknown").
func SeasonLabel(season int) string {
	if season <= 0 {
		return "unknown"
	}
	return strconv.Itoa(season)
}
