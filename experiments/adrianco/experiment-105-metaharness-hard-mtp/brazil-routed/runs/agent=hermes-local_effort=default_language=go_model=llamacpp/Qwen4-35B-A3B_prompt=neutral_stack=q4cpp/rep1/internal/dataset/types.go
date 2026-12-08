// Package dataset loads the six provided Kaggle CSV files into typed,
// normalized records and builds the lookup indexes used by the knowledge
// graph and query layers.
//
// Loading responsibilities:
//
//   - parse every file with its own column mapping (the schemas differ)
//   - canonicalize team names via internal/normalize so cross-file joins work
//   - parse dates in ISO and Brazilian formats, seasons, and goal values
//   - deduplicate matches that the same fixture records in two files
//     (Brasileirao_Matches.csv vs novo_campeonato_brasileiro.csv for the
//     Brasileirão, Brazilian_Cup_Matches.csv vs BR-Football-Dataset.csv for
//     the Copa do Brasil), keeping the first source by priority
//   - collect data-quality warnings instead of failing on bad rows
package dataset

import (
	"strconv"
	"strings"
	"time"
)

// Competition identifiers used across the server.
const (
	CompBrasileirao  = "brasileirao"
	CompCopaBrasil   = "copa-do-brasil"
	CompLibertadores = "libertadores"
	CompSerieA       = "serie-a"
	CompSerieB       = "serie-b"
	CompSerieC       = "serie-c"
)

// leagueCompetitions lists competitions whose format is a double round-robin
// league, i.e. those for which a standings table can be calculated.
var leagueCompetitions = map[string]bool{
	CompBrasileirao: true,
	CompSerieA:      true,
	CompSerieB:      true,
	CompSerieC:      true,
}

// IsLeagueFormat reports whether a competition supports a standings table.
func IsLeagueFormat(compID string) bool { return leagueCompetitions[compID] }

// CompetitionDisplay maps competition IDs to human-friendly names.
var CompetitionDisplay = map[string]string{
	CompBrasileirao:  "Brasileirão Série A",
	CompCopaBrasil:   "Copa do Brasil",
	CompLibertadores: "Copa Libertadores",
	CompSerieA:       "Série A (extended dataset)",
	CompSerieB:       "Série B (extended dataset)",
	CompSerieC:       "Série C (extended dataset)",
}

// ExtendedStats holds the extra columns of BR-Football-Dataset.csv.
type ExtendedStats struct {
	Corners      int
	Shots        int
	Attacks      int
	TotalCorners int
	HTResult     string // half-time result from the home team's perspective
	ATResult     string // full-time result label as provided
	KickoffTime  string
}

// Match is one fixture from any of the five match files.
type Match struct {
	ID          int
	Source      string // base file name, e.g. "Brasileirao_Matches.csv"
	Competition string // competition ID (see Comp* constants)
	Season      int    // 0 = unknown
	Date        time.Time
	DateRaw     string
	HomeTeam    string // raw name as in the file
	AwayTeam    string
	HomeKey     string // canonical team key
	AwayKey     string
	HomeGoals   int
	AwayGoals   int
	Round       string // league round (Brasileirão) or cup round ("8" = Copa do Brasil final)
	Stage       string // Libertadores stage
	Tournament  string // raw tournament label (BR-Football dataset)
	Stadium     string // novo_campeonato_brasileiro.csv "Arena"
	Winner      string // novo_campeonato_brasileiro.csv "Vencedor"
	ExternalID  string // novo_campeonato_brasileiro.csv "ID"
	Extended    *ExtendedStats
	AlsoIn      []string // additional source files recording the same fixture
}

// Result derives the outcome from the home team's perspective.
func (m Match) Result() string {
	switch {
	case m.HomeGoals > m.AwayGoals:
		return "H"
	case m.HomeGoals < m.AwayGoals:
		return "A"
	default:
		return "D"
	}
}

// GoalDifference returns the winning margin (absolute).
func (m Match) GoalDifference() int {
	d := m.HomeGoals - m.AwayGoals
	if d < 0 {
		return -d
	}
	return d
}

// Player is one row of the FIFA player database.
type Player struct {
	ID            string
	Name          string
	NameKey       string // folded, lowercased name for search
	Age           int
	Nationality   string
	Overall       int
	Potential     int
	Club          string // raw club name
	ClubKey       string // canonical team key ("" when the club cannot be mapped)
	Position      string
	JerseyNumber  string
	Height        string
	Weight        string
	PreferredFoot string
	WorkRate      string
	Value         string
	Wage          string
	ContractUntil string
	Skills        map[string]int // Crossing, Finishing, Dribbling, ... (29 columns)
}

// PositionGroup classifies a FIFA position code into gk/def/mid/att.
func PositionGroup(pos string) string {
	switch strings.ToUpper(strings.TrimSpace(pos)) {
	case "GK":
		return "gk"
	case "LB", "LWB", "CB", "LCB", "RCB", "RB", "RWB":
		return "def"
	case "LM", "LCM", "CM", "RCM", "RM", "LDM", "CDM", "RDM", "LAM", "CAM", "RAM":
		return "mid"
	case "LW", "RW", "LF", "CF", "RF", "LS", "ST", "RS":
		return "att"
	default:
		return ""
	}
}

// TeamInfo is the canonical team index entry built while loading.
type TeamInfo struct {
	Key          string
	Display      string
	Matches      int
	FirstSeen    time.Time
	LastSeen     time.Time
	Competitions map[string]int // competition ID -> matches involved
}

// CompetitionInfo summarizes one competition across its sources.
type CompetitionInfo struct {
	ID        string
	Display   string
	Sources   []string
	Seasons   []int
	Matches   int
	FirstDate time.Time
	LastDate  time.Time
	IsLeague  bool
}

// FileReport records load statistics for one CSV file.
type FileReport struct {
	Path        string
	RowsRead    int
	RowsKept    int
	RowsSkipped int
	Warnings    []string
}

// Dataset is the fully loaded, indexed snapshot of all six CSV files.
type Dataset struct {
	Matches []Match
	Players []Player
	Teams   map[string]*TeamInfo

	// Indexes (built after loading and deduplication).
	ByCompetitionSeason  map[string][]int // "comp:season" -> match IDs
	ByTeam               map[string][]int // team key -> match IDs
	PlayersByNameKey     map[string][]int // folded name -> player indices
	PlayersByClubKey     map[string][]int // club key -> player indices
	PlayersByNationality map[string][]int // folded nationality -> player indices

	Competitions map[string]*CompetitionInfo
	Reports      []FileReport
	Warnings     []string // notable data-quality warnings (capped)

	dedupRemoved       int
	selfMatchesSkipped int
}

// DedupRemoved reports how many duplicate fixture records were dropped.
func (ds *Dataset) DedupRemoved() int { return ds.dedupRemoved }

// SelfMatchesSkipped reports how many artifact rows (home club == away club
// after normalization) were skipped during loading.
func (ds *Dataset) SelfMatchesSkipped() int { return ds.selfMatchesSkipped }

// SeasonKey returns the composite index key for a competition+season.
func SeasonKey(compID string, season int) string {
	return compID + ":" + strconv.Itoa(season)
}
