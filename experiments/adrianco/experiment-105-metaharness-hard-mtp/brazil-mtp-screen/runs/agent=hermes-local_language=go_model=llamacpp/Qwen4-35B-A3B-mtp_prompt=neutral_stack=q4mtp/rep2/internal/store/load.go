package store

import (
	"encoding/csv"
	"fmt"
	"os"
	"sort"
	"strconv"
	"strings"

	"brazilian-soccer-mcp/internal/textutil"
)

// positionGroups maps FIFA position codes to playing-position groups.
var positionGroups = map[string]string{
	"GK": "Goalkeeper",
	"CB": "Defender", "LCB": "Defender", "RCB": "Defender",
	"LB": "Defender", "RB": "Defender", "LWB": "Defender", "RWB": "Defender",
	"CM": "Midfielder", "LCM": "Midfielder", "RCM": "Midfielder",
	"CDM": "Midfielder", "LDM": "Midfielder", "RDM": "Midfielder",
	"CAM": "Midfielder", "LM": "Midfielder", "RM": "Midfielder",
	"LAM": "Midfielder", "RAM": "Midfielder",
	"ST": "Forward", "LS": "Forward", "RS": "Forward", "CF": "Forward",
	"LW": "Forward", "RW": "Forward", "LF": "Forward", "RF": "Forward",
}

// PositionGroup returns the group ("Goalkeeper", "Defender", "Midfielder",
// "Forward") for a FIFA position code, or "" when unknown.
func PositionGroup(pos string) string { return positionGroups[strings.TrimSpace(pos)] }

// skillColumns are the FIFA attribute columns captured per player.
var skillColumns = []string{
	"Crossing", "Finishing", "HeadingAccuracy", "ShortPassing", "Volleys",
	"Dribbling", "Curve", "FKAccuracy", "LongPassing", "BallControl",
	"Acceleration", "SprintSpeed", "Agility", "Reactions", "Balance",
	"ShotPower", "Jumping", "Stamina", "Strength", "LongShots", "Aggression",
	"Interceptions", "Positioning", "Vision", "Penalties", "Composure",
	"Marking", "StandingTackle", "SlidingTackle",
	"GKDiving", "GKHandling", "GKKicking", "GKPositioning", "GKReflexes",
}

// csvFile is a parsed CSV with a column-name → index map.
type csvFile struct {
	rows   [][]string
	cols   map[string]int
	Header []string
}

func openCSV(path string) (*csvFile, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1
	r.LazyQuotes = true
	r.TrimLeadingSpace = true
	header, err := r.Read()
	if err != nil {
		return nil, fmt.Errorf("reading header: %w", err)
	}
	if len(header) > 0 {
		header[0] = textutil.StripBOM(header[0])
	}
	rows, err := r.ReadAll()
	if err != nil {
		return nil, fmt.Errorf("reading rows: %w", err)
	}
	cols := make(map[string]int, len(header))
	for i, h := range header {
		cols[strings.ToLower(strings.TrimSpace(h))] = i
	}
	return &csvFile{rows: rows, cols: cols, Header: header}, nil
}

// col returns the column index for a header name, or -1.
func (c *csvFile) col(name string) int {
	if i, ok := c.cols[strings.ToLower(name)]; ok {
		return i
	}
	return -1
}

// get safely fetches a field.
func (c *csvFile) get(row []string, idx int) string {
	if idx < 0 || idx >= len(row) {
		return ""
	}
	return strings.TrimSpace(row[idx])
}

// parseInt tolerates "3", "3.0", "", "NA", "-" (returns 0, false).
func parseInt(s string) (int, bool) {
	s = strings.TrimSpace(s)
	if s == "" || s == "NA" || s == "-" {
		return 0, false
	}
	if n, err := strconv.Atoi(s); err == nil {
		return n, true
	}
	if f, err := strconv.ParseFloat(s, 64); err == nil {
		return int(f + 0.5), true // "1.0" → 1
	}
	return 0, false
}

// parseIntFIFA handles values like "88+2" (base rating plus modifier).
func parseIntFIFA(s string) int {
	s = strings.TrimSpace(s)
	if i := strings.IndexByte(s, '+'); i >= 0 {
		s = s[:i]
	}
	n, _ := strconv.Atoi(strings.TrimSpace(s))
	return n
}

// buildMatch assembles a Match from normalized parts and indexes it.
func (s *Store) buildMatch(source, comp, dateRaw string, season int, homeRaw, awayRaw string,
	homeGoalsRaw, awayGoalsRaw string, round, stage, venue, note string) (Match, bool) {

	home := textutil.NormalizeTeam(homeRaw).WithFamily()
	away := textutil.NormalizeTeam(awayRaw).WithFamily()
	if home.Base == "" || away.Base == "" {
		return Match{}, false
	}
	date, dateOK := textutil.ParseDate(dateRaw)
	hg, hgOK := parseInt(homeGoalsRaw)
	ag, agOK := parseInt(awayGoalsRaw)

	m := Match{
		Source:      source,
		Competition: comp,
		Date:        date,
		DateRaw:     strings.TrimSpace(dateRaw),
		Season:      season,
		HomeTeam:    strings.TrimSpace(homeRaw),
		AwayTeam:    strings.TrimSpace(awayRaw),
		HomeBase:    home.Base,
		AwayBase:    away.Base,
		HomeKeys:    home.Keys,
		AwayKeys:    away.Keys,
		HomeState:   home.State,
		AwayState:   away.State,
		HomeGoals:   -1,
		AwayGoals:   -1,
		GoalsValid:  hgOK && agOK,
		Round:       strings.TrimSpace(round),
		Stage:       strings.TrimSpace(stage),
		Venue:       strings.TrimSpace(venue),
		Note:        strings.TrimSpace(note),
	}
	if hgOK {
		m.HomeGoals = hg
	}
	if agOK {
		m.AwayGoals = ag
	}
	if m.Season == 0 && dateOK {
		m.Season = date.Year()
	}
	m.ID = s.addMatch(m)
	return m, true
}

// loadBrasileirao reads Brasileirao_Matches.csv (2012-2022, state-suffixed
// team names, ISO datetimes).
func (s *Store) loadBrasileirao(path string) (FileStats, error) {
	const file = "Brasileirao_Matches.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iDT := c.col("datetime")
	iHome, iAway := c.col("home_team"), c.col("away_team")
	iHG, iAG, iSeason, iRound := c.col("home_goal"), c.col("away_goal"), c.col("season"), c.col("round")

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		season, _ := parseInt(c.get(row, iSeason))
		m, ok := s.buildMatch(file, CompBrasileirao, c.get(row, iDT), season,
			c.get(row, iHome), c.get(row, iAway),
			c.get(row, iHG), c.get(row, iAG),
			c.get(row, iRound), "", "", "")
		if !ok {
			st.Impaired++
			continue
		}
		st.Kept++
		if !m.GoalsValid || m.Date.IsZero() {
			st.Impaired++
		}
	}
	return st, nil
}

// loadNovoCampeonato reads novo_campeonato_brasileiro.csv (2003-2019,
// accented names, DD/MM/YYYY dates, stadium column).
func (s *Store) loadNovoCampeonato(path string) (FileStats, error) {
	const file = "novo_campeonato_brasileiro.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iData, iAno, iRodada := c.col("data"), c.col("ano"), c.col("rodada")
	iHome, iAway := c.col("equipe_mandante"), c.col("equipe_visitante")
	iHG, iAG := c.col("gols_mandante"), c.col("gols_visitante")
	iArena := c.col("arena")

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		season, _ := parseInt(c.get(row, iAno))
		m, ok := s.buildMatch(file, CompBrasileirao, c.get(row, iData), season,
			c.get(row, iHome), c.get(row, iAway),
			c.get(row, iHG), c.get(row, iAG),
			c.get(row, iRodada), "", c.get(row, iArena), "")
		if !ok {
			st.Impaired++
			continue
		}
		st.Kept++
		if !m.GoalsValid || m.Date.IsZero() {
			st.Impaired++
		}
	}
	return st, nil
}

// loadCopaDoBrasil reads Brazilian_Cup_Matches.csv (2012-2021, numbered
// rounds, very heterogeneous team names from all over Brazil).
func (s *Store) loadCopaDoBrasil(path string) (FileStats, error) {
	const file = "Brazilian_Cup_Matches.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iRound, iDT := c.col("round"), c.col("datetime")
	iHome, iAway := c.col("home_team"), c.col("away_team")
	iHG, iAG, iSeason := c.col("home_goal"), c.col("away_goal"), c.col("season")

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		season, _ := parseInt(c.get(row, iSeason))
		m, ok := s.buildMatch(file, CompCopaDoBrasil, c.get(row, iDT), season,
			c.get(row, iHome), c.get(row, iAway),
			c.get(row, iHG), c.get(row, iAG),
			c.get(row, iRound), "", "", "")
		if !ok {
			st.Impaired++
			continue
		}
		st.Kept++
		if !m.GoalsValid || m.Date.IsZero() {
			st.Impaired++
		}
	}
	return st, nil
}

// loadLibertadores reads Libertadores_Matches.csv (2013-2022 plus one
// "NA"-season row with missing scores).
func (s *Store) loadLibertadores(path string) (FileStats, error) {
	const file = "Libertadores_Matches.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iDT, iHome, iAway := c.col("datetime"), c.col("home_team"), c.col("away_team")
	iHG, iAG, iSeason, iStage := c.col("home_goal"), c.col("away_goal"), c.col("season"), c.col("stage")

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		seasonRaw := c.get(row, iSeason)
		season, _ := parseInt(seasonRaw)
		note := ""
		if season == 0 && seasonRaw != "" {
			note = "season value \"" + seasonRaw + "\" not a year"
		}
		m, ok := s.buildMatch(file, CompLibertadores, c.get(row, iDT), season,
			c.get(row, iHome), c.get(row, iAway),
			c.get(row, iHG), c.get(row, iAG),
			"", c.get(row, iStage), "", note)
		if !ok {
			st.Impaired++
			continue
		}
		st.Kept++
		if !m.GoalsValid || m.Date.IsZero() || note != "" {
			st.Impaired++
		}
	}
	return st, nil
}

// brfbTournament maps BR-Football tournament names to canonical IDs.
var brfbTournament = map[string]string{
	"serie a":        CompBrasileirao,
	"serie b":        CompSerieB,
	"serie c":        CompSerieC,
	"copa do brasil": CompCopaDoBrasil,
}

// loadBRFootball reads BR-Football-Dataset.csv (2014-2023, extended match
// statistics, separate date and time columns, float scores).
func (s *Store) loadBRFootball(path string) (FileStats, error) {
	const file = "BR-Football-Dataset.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iTourn, iHome, iAway := c.col("tournament"), c.col("home"), c.col("away")
	iHG, iAG := c.col("home_goal"), c.col("away_goal")
	iDate, iTime := c.col("date"), c.col("time")
	iHCor, iACor := c.col("home_corner"), c.col("away_corner")
	iHAtt, iAAtt := c.col("home_attack"), c.col("away_attack")
	iHSh, iASh := c.col("home_shots"), c.col("away_shots")
	iHT, iAT, iTC := c.col("ht_result"), c.col("at_result"), c.col("total_corners")

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		tournRaw := c.get(row, iTourn)
		comp, known := brfbTournament[strings.ToLower(tournRaw)]
		if !known {
			comp = "Other: " + tournRaw
		}
		dateRaw := c.get(row, iDate)
		season := 0
		if y, ok := textutil.ParseDate(dateRaw); ok {
			season = y.Year()
		}
		m, ok := s.buildMatch(file, comp, dateRaw, season,
			c.get(row, iHome), c.get(row, iAway),
			c.get(row, iHG), c.get(row, iAG),
			"", "", "", "")
		if !ok {
			st.Impaired++
			continue
		}
		hc, _ := parseInt(c.get(row, iHCor))
		ac, _ := parseInt(c.get(row, iACor))
		ha, _ := parseInt(c.get(row, iHAtt))
		aa, _ := parseInt(c.get(row, iAAtt))
		hs, _ := parseInt(c.get(row, iHSh))
		as, _ := parseInt(c.get(row, iASh))
		tc, _ := parseInt(c.get(row, iTC))
		m.Stats = &MatchStats{
			HomeCorners: hc, AwayCorners: ac,
			HomeAttacks: ha, AwayAttacks: aa,
			HomeShots: hs, AwayShots: as,
			TotalCorners: tc,
			HTResult:     c.get(row, iHT),
			ATResult:     c.get(row, iAT),
			Kickoff:      c.get(row, iTime),
		}
		// Attach the stats to the already-appended slice element (m is a copy
		// returned by buildMatch; m.ID is its index in s.Matches).
		s.Matches[m.ID].Stats = m.Stats
		st.Kept++
		if !m.GoalsValid || m.Date.IsZero() {
			st.Impaired++
		}
	}
	return st, nil
}

// loadFIFAPlayers reads fifa_data.csv (18k players; BOM-prefixed header).
func (s *Store) loadFIFAPlayers(path string) (FileStats, error) {
	const file = "fifa_data.csv"
	c, err := openCSV(path)
	if err != nil {
		return FileStats{File: file}, err
	}
	st := FileStats{File: file}
	iID, iName, iAge := c.col("id"), c.col("name"), c.col("age")
	iNat, iOverall, iPotential := c.col("nationality"), c.col("overall"), c.col("potential")
	iClub, iPos, iJersey := c.col("club"), c.col("position"), c.col("jersey number")
	iHeight, iWeight := c.col("height"), c.col("weight")
	iValue, iWage := c.col("value"), c.col("wage")
	iFoot, iWork, iSkill := c.col("preferred foot"), c.col("work rate"), c.col("skill moves")
	iWeak, iRep := c.col("weak foot"), c.col("international reputation")
	iJoined, iContract := c.col("joined"), c.col("contract valid until")
	skillIdx := make(map[string]int, len(skillColumns))
	for _, sc := range skillColumns {
		skillIdx[sc] = c.col(sc)
	}

	for _, row := range c.rows {
		st.Rows++
		if len(row) == 0 {
			continue
		}
		name := c.get(row, iName)
		if name == "" {
			st.Impaired++
			continue
		}
		id, _ := parseInt(c.get(row, iID))
		age, _ := parseInt(c.get(row, iAge))
		overall, _ := parseInt(c.get(row, iOverall))
		potential, _ := parseInt(c.get(row, iPotential))
		weak, _ := parseInt(c.get(row, iWeak))
		rep, _ := parseInt(c.get(row, iRep))
		pos := c.get(row, iPos)
		nat := c.get(row, iNat)
		club := c.get(row, iClub)
		skills := make(map[string]int, len(skillColumns))
		for sc, idx := range skillIdx {
			if idx >= 0 {
				if v := c.get(row, idx); v != "" {
					skills[sc] = parseIntFIFA(v)
				}
			}
		}
		p := Player{
			ID:            id,
			Name:          name,
			Age:           age,
			Nationality:   nat,
			NatKey:        textutil.FoldAccents(nat),
			Overall:       overall,
			Potential:     potential,
			Club:          club,
			ClubKey:       textutil.FoldAccents(club),
			Position:      pos,
			PosGroup:      PositionGroup(pos),
			JerseyNum:     c.get(row, iJersey),
			Height:        c.get(row, iHeight),
			Weight:        c.get(row, iWeight),
			Value:         c.get(row, iValue),
			Wage:          c.get(row, iWage),
			PrefFoot:      c.get(row, iFoot),
			WorkRate:      c.get(row, iWork),
			SkillMoves:    c.get(row, iSkill),
			WeakFoot:      weak,
			IntReputation: rep,
			Joined:        c.get(row, iJoined),
			ContractUntil: c.get(row, iContract),
			Skills:        skills,
		}
		s.Players = append(s.Players, p)
		pid := len(s.Players) - 1
		if p.NatKey != "" {
			s.playersByNat[p.NatKey] = append(s.playersByNat[p.NatKey], pid)
		}
		st.Kept++
	}
	return st, nil
}

// SortedSeasons lists every season present in the corpus, ascending.
func (s *Store) SortedSeasons() []int {
	out := make([]int, 0, len(s.bySeason))
	for y := range s.bySeason {
		out = append(out, y)
	}
	sort.Ints(out)
	return out
}
