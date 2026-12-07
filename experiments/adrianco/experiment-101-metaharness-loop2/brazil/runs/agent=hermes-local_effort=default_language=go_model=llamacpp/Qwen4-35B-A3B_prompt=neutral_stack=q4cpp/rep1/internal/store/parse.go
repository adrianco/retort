package store

import (
	"encoding/csv"
	"fmt"
	"io"
	"os"
	"strconv"
	"strings"
	"time"
)

// Canonical competition names used across the store.
const (
	CompBrasileirao  = "Brasileirão"
	CompCopaDoBrasil = "Copa do Brasil"
	CompLibertadores = "Copa Libertadores"
	CompSerieB       = "Série B"
	CompSerieC       = "Série C"
)

// Dedup groups: matches from different files that describe the same
// competition belong to the same group and are deduplicated against each
// other. League groups dedupe on (group, season, home, away); knockout groups
// additionally require the dates to be within one day (two-legged ties are
// ~7 days apart and must stay distinct).
const (
	GroupBrasileirao  = "brasileirao"
	GroupCup          = "cup"
	GroupLibertadores = "libertadores"
	GroupSerieB       = "serieb"
	GroupSerieC       = "seriec"
)

// leagueGroup reports whether a dedup group is a league (round-robin) format.
func leagueGroup(group string) bool {
	return group == GroupBrasileirao || group == GroupSerieB || group == GroupSerieC
}

// RawMatch is a match as parsed from a CSV source, before team-name
// resolution and deduplication.
type RawMatch struct {
	SourceFile  string
	Group       string
	Competition string
	Priority    int // lower wins when the same match appears in two sources
	Season      int
	Round       string
	Stage       string
	DateStr     string
	Date        time.Time
	HasDate     bool
	HomeRaw     string
	AwayRaw     string
	HomeTeam    string // canonical (filled in by resolve step)
	AwayTeam    string
	HomeGoals   int
	AwayGoals   int
	Played      bool
	HomeState   string
	AwayState   string
	Extra       map[string]string
}

// csvFile wraps encoding/csv with BOM-tolerant, case-insensitive header lookup.
type csvFile struct {
	f    *os.File
	r    *csv.Reader
	cols map[string]int
}

func openCSVFile(path string) (*csvFile, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1 // tolerate ragged rows
	r.LazyQuotes = true
	r.TrimLeadingSpace = true
	header, err := r.Read()
	if err != nil {
		f.Close()
		return nil, fmt.Errorf("%s: reading header: %w", path, err)
	}
	cols := make(map[string]int, len(header))
	for i, h := range header {
		h = strings.TrimSpace(strings.TrimPrefix(h, "\ufeff"))
		cols[strings.ToLower(h)] = i
	}
	return &csvFile{f: f, r: r, cols: cols}, nil
}

func (c *csvFile) Close() { c.f.Close() }

func (c *csvFile) col(names ...string) int {
	for _, n := range names {
		if i, ok := c.cols[strings.ToLower(n)]; ok {
			return i
		}
	}
	return -1
}

func (c *csvFile) get(row []string, i int) string {
	if i < 0 || i >= len(row) {
		return ""
	}
	return strings.TrimSpace(strings.TrimPrefix(row[i], "\ufeff"))
}

// parseFlexibleInt parses "3", "3.0" and similar; "NA", "-", "" are not valid.
func parseFlexibleInt(s string) (int, bool) {
	s = strings.TrimSpace(strings.TrimPrefix(s, "\ufeff"))
	if s == "" {
		return 0, false
	}
	if n, err := strconv.Atoi(s); err == nil {
		return n, true
	}
	if f, err := strconv.ParseFloat(s, 64); err == nil {
		return int(f), true
	}
	return 0, false
}

var dateLayouts = []string{
	"2006-01-02 15:04:05",
	"2006-01-02T15:04:05",
	"2006-01-02 15:04",
	"2006-01-02",
	"02/01/2006 15:04:05",
	"02/01/2006",
}

// parseFlexibleDate handles the date formats present in the datasets:
// ISO with/without time ("2023-09-24", "2012-05-19 18:30:00") and Brazilian
// DD/MM/YYYY ("29/03/2003"). "NA"/"-"/empty are invalid.
func parseFlexibleDate(s string) (time.Time, bool) {
	s = strings.TrimSpace(strings.TrimPrefix(s, "\ufeff"))
	if s == "" || s == "NA" || s == "-" {
		return time.Time{}, false
	}
	for _, layout := range dateLayouts {
		if t, err := time.Parse(layout, s); err == nil {
			return t, true
		}
	}
	return time.Time{}, false
}

func extraSet(extra map[string]string, key, value string) {
	if value != "" && value != "NA" && value != "-" {
		if extra == nil {
			extra = make(map[string]string)
		}
		extra[key] = value
	}
}

// parseBrasileirao parses Brasileirao_Matches.csv (2012-2022, Serie A).
func parseBrasileirao(path string) ([]RawMatch, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	iDT, iHome, iHomeSt := c.col("datetime"), c.col("home_team"), c.col("home_team_state")
	iAway, iAwaySt, iHG, iAG := c.col("away_team"), c.col("away_team_state"), c.col("home_goal"), c.col("away_goal")
	iSeason, iRound := c.col("season"), c.col("round")
	var out []RawMatch
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		home, away := c.get(row, iHome), c.get(row, iAway)
		if home == "" || away == "" {
			continue
		}
		date, hasDate := parseFlexibleDate(c.get(row, iDT))
		season, _ := parseFlexibleInt(c.get(row, iSeason))
		hg, played := parseFlexibleInt(c.get(row, iHG))
		ag, playedAway := parseFlexibleInt(c.get(row, iAG))
		m := RawMatch{
			SourceFile:  "Brasileirao_Matches.csv",
			Group:       GroupBrasileirao,
			Competition: CompBrasileirao,
			Priority:    0,
			Season:      season,
			Round:       c.get(row, iRound),
			DateStr:     c.get(row, iDT),
			Date:        date,
			HasDate:     hasDate,
			HomeRaw:     home,
			AwayRaw:     away,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Played:      played && playedAway,
			HomeState:   c.get(row, iHomeSt),
			AwayState:   c.get(row, iAwaySt),
		}
		out = append(out, m)
	}
	return out, nil
}

// parseNovo parses novo_campeonato_brasileiro.csv (historical 2003-2019).
func parseNovo(path string) ([]RawMatch, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	iID, iData, iAno, iRodada := c.col("ID"), c.col("Data"), c.col("Ano"), c.col("Rodada")
	iHome, iAway := c.col("Equipe_mandante"), c.col("Equipe_visitante")
	iHG, iAG := c.col("Gols_mandante"), c.col("Gols_visitante")
	iHomeSt, iAwaySt := c.col("Mandante_UF"), c.col("Visitante_UF")
	iVencedor, iArena := c.col("Vencedor"), c.col("Arena")
	var out []RawMatch
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		home, away := c.get(row, iHome), c.get(row, iAway)
		if home == "" || away == "" {
			continue
		}
		date, hasDate := parseFlexibleDate(c.get(row, iData))
		season, _ := parseFlexibleInt(c.get(row, iAno))
		hg, played := parseFlexibleInt(c.get(row, iHG))
		ag, playedAway := parseFlexibleInt(c.get(row, iAG))
		m := RawMatch{
			SourceFile:  "novo_campeonato_brasileiro.csv",
			Group:       GroupBrasileirao,
			Competition: CompBrasileirao,
			Priority:    1,
			Season:      season,
			Round:       c.get(row, iRodada),
			DateStr:     c.get(row, iData),
			Date:        date,
			HasDate:     hasDate,
			HomeRaw:     home,
			AwayRaw:     away,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Played:      played && playedAway,
			HomeState:   c.get(row, iHomeSt),
			AwayState:   c.get(row, iAwaySt),
			Extra:       map[string]string{},
		}
		extraSet(m.Extra, "arena", c.get(row, iArena))
		extraSet(m.Extra, "vencedor", c.get(row, iVencedor))
		extraSet(m.Extra, "id", c.get(row, iID))
		out = append(out, m)
	}
	return out, nil
}

// parseCup parses Brazilian_Cup_Matches.csv (Copa do Brasil 2012-2021).
func parseCup(path string) ([]RawMatch, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	iRound, iDT := c.col("round"), c.col("datetime")
	iHome, iAway, iHG, iAG := c.col("home_team"), c.col("away_team"), c.col("home_goal"), c.col("away_goal")
	iSeason := c.col("season")
	var out []RawMatch
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		home, away := c.get(row, iHome), c.get(row, iAway)
		if home == "" || away == "" {
			continue
		}
		date, hasDate := parseFlexibleDate(c.get(row, iDT))
		season, _ := parseFlexibleInt(c.get(row, iSeason))
		hg, played := parseFlexibleInt(c.get(row, iHG))
		ag, playedAway := parseFlexibleInt(c.get(row, iAG))
		out = append(out, RawMatch{
			SourceFile:  "Brazilian_Cup_Matches.csv",
			Group:       GroupCup,
			Competition: CompCopaDoBrasil,
			Priority:    0,
			Season:      season,
			Round:       c.get(row, iRound),
			DateStr:     c.get(row, iDT),
			Date:        date,
			HasDate:     hasDate,
			HomeRaw:     home,
			AwayRaw:     away,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Played:      played && playedAway,
		})
	}
	return out, nil
}

// parseLibertadores parses Libertadores_Matches.csv (2013-2022, includes
// non-Brazilian clubs).
func parseLibertadores(path string) ([]RawMatch, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	iDT := c.col("datetime")
	iHome, iAway, iHG, iAG := c.col("home_team"), c.col("away_team"), c.col("home_goal"), c.col("away_goal")
	iSeason, iStage := c.col("season"), c.col("stage")
	var out []RawMatch
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		home, away := c.get(row, iHome), c.get(row, iAway)
		if home == "" || away == "" {
			continue
		}
		date, hasDate := parseFlexibleDate(c.get(row, iDT))
		season, _ := parseFlexibleInt(c.get(row, iSeason))
		hg, played := parseFlexibleInt(c.get(row, iHG))
		ag, playedAway := parseFlexibleInt(c.get(row, iAG))
		out = append(out, RawMatch{
			SourceFile:  "Libertadores_Matches.csv",
			Group:       GroupLibertadores,
			Competition: CompLibertadores,
			Priority:    0,
			Season:      season,
			Stage:       strings.ToLower(c.get(row, iStage)),
			DateStr:     c.get(row, iDT),
			Date:        date,
			HasDate:     hasDate,
			HomeRaw:     home,
			AwayRaw:     away,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Played:      played && playedAway,
		})
	}
	return out, nil
}

// bfTournament maps the BR-Football-Dataset tournament column to canonical
// competition + dedup group + source priority. "Serie A" in this dataset is
// the Brazilian Série A (Brasileirão); its dates run one day ahead of the
// other sources for the same fixtures (timezone artifact), which the fuzzy
// cup dedup and the league key dedup both accommodate.
func bfTournament(t string) (competition, group string, priority int, ok bool) {
	switch strings.ToLower(strings.TrimSpace(t)) {
	case "serie a", "série a":
		return CompBrasileirao, GroupBrasileirao, 2, true
	case "copa do brasil":
		return CompCopaDoBrasil, GroupCup, 1, true
	case "serie b", "série b":
		return CompSerieB, GroupSerieB, 0, true
	case "serie c", "série c":
		return CompSerieC, GroupSerieC, 0, true
	}
	return "", "", 0, false
}

// parseBRFootball parses BR-Football-Dataset.csv (2014-2023, multiple
// divisions plus Copa do Brasil, with corner/attack/shot statistics).
func parseBRFootball(path string) ([]RawMatch, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()
	iTournament := c.col("tournament")
	iHome, iHG, iAG, iAway := c.col("home"), c.col("home_goal"), c.col("away_goal"), c.col("away")
	iHCor, iACor := c.col("home_corner"), c.col("away_corner")
	iHAtt, iAAtt := c.col("home_attack"), c.col("away_attack")
	iHSh, iASh := c.col("home_shots"), c.col("away_shots")
	iTime, iDate := c.col("time"), c.col("date")
	iHT, iAT, iTCorner := c.col("ht_result"), c.col("at_result"), c.col("total_corners")
	var out []RawMatch
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		home, away := c.get(row, iHome), c.get(row, iAway)
		if home == "" || away == "" {
			continue
		}
		competition, group, priority, ok := bfTournament(c.get(row, iTournament))
		if !ok {
			continue // unknown tournament: skip
		}
		dateStr := c.get(row, iDate)
		date, hasDate := parseFlexibleDate(dateStr)
		season := 0
		if hasDate {
			season = date.Year()
		}
		hg, played := parseFlexibleInt(c.get(row, iHG))
		ag, playedAway := parseFlexibleInt(c.get(row, iAG))
		m := RawMatch{
			SourceFile:  "BR-Football-Dataset.csv",
			Group:       group,
			Competition: competition,
			Priority:    priority,
			Season:      season,
			DateStr:     dateStr,
			Date:        date,
			HasDate:     hasDate,
			HomeRaw:     home,
			AwayRaw:     away,
			HomeGoals:   hg,
			AwayGoals:   ag,
			Played:      played && playedAway,
			Extra:       map[string]string{},
		}
		extraSet(m.Extra, "time", c.get(row, iTime))
		extraSet(m.Extra, "home_corner", c.get(row, iHCor))
		extraSet(m.Extra, "away_corner", c.get(row, iACor))
		extraSet(m.Extra, "total_corners", c.get(row, iTCorner))
		extraSet(m.Extra, "home_attack", c.get(row, iHAtt))
		extraSet(m.Extra, "away_attack", c.get(row, iAAtt))
		extraSet(m.Extra, "home_shots", c.get(row, iHSh))
		extraSet(m.Extra, "away_shots", c.get(row, iASh))
		extraSet(m.Extra, "ht_result", c.get(row, iHT))
		extraSet(m.Extra, "at_result", c.get(row, iAT))
		out = append(out, m)
	}
	return out, nil
}
