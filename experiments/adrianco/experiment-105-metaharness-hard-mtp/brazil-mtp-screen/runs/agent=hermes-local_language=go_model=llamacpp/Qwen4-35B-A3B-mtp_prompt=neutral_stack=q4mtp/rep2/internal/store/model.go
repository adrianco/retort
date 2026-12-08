// Package store loads the Brazilian soccer Kaggle datasets from disk into
// in-memory structures with lookup indexes.
//
// All six provided CSV files are loaded once at startup (total ~24k matches
// and ~18k players, a few tens of MB) so that every MCP tool query is served
// from memory well within the spec's latency budgets.
package store

import "time"

// Canonical competition identifiers (ASCII, used as map keys and in JSON
// output). Display names with accents live in CompetitionDisplay.
const (
	CompBrasileirao  = "Brasileirao"
	CompSerieB       = "Brasileirao Serie B"
	CompSerieC       = "Brasileirao Serie C"
	CompCopaDoBrasil = "Copa do Brasil"
	CompLibertadores = "Libertadores"
)

// CompetitionDisplay maps canonical competition IDs to accented display
// names for human-readable output.
var CompetitionDisplay = map[string]string{
	CompBrasileirao:  "Brasileirão (Série A)",
	CompSerieB:       "Brasileirão (Série B)",
	CompSerieC:       "Brasileirão (Série C)",
	CompCopaDoBrasil: "Copa do Brasil",
	CompLibertadores: "Copa Libertadores",
}

// MatchStats holds the extended statistics from BR-Football-Dataset.csv.
type MatchStats struct {
	HomeCorners  int
	AwayCorners  int
	HomeAttacks  int
	AwayAttacks  int
	HomeShots    int
	AwayShots    int
	TotalCorners int
	HTResult     string // half-time result from the home team's perspective
	ATResult     string // all-time (full-time) result from the home team's perspective
	Kickoff      string // kick-off time as written in the file
}

// Match is one row of match data from any of the five match files.
type Match struct {
	ID          int    // sequential index across all sources
	Source      string // originating file, e.g. "Brasileirao_Matches.csv"
	Competition string // canonical competition ID (see Comp* constants)

	Date    time.Time // parsed kick-off; zero when unparseable
	DateRaw string    // date as written in the file
	Season  int       // season year; 0 when unknown

	HomeTeam  string // raw team name as written in the file
	AwayTeam  string
	HomeBase  string   // canonical base key of the home team
	AwayBase  string   // canonical base key of the away team
	HomeKeys  []string // all normalized keys of the home team
	AwayKeys  []string // all normalized keys of the away team
	HomeState string   // state qualifier if present
	AwayState string

	HomeGoals  int // -1 when the file value was unparseable ("NA", "-")
	AwayGoals  int
	GoalsValid bool // false when either score could not be parsed

	Round string // league/cup round number as written
	Stage string // tournament stage (Libertadores)
	Venue string // stadium (novo_campeonato_brasileiro)
	Note  string // data-quality note, e.g. "score missing in source"

	Stats *MatchStats // BR-Football extended stats, nil otherwise
}

// Winner reports "home", "away" or "draw" for a match with valid goals.
func (m Match) Winner() string {
	if !m.GoalsValid {
		return ""
	}
	switch {
	case m.HomeGoals > m.AwayGoals:
		return "home"
	case m.HomeGoals < m.AwayGoals:
		return "away"
	default:
		return "draw"
	}
}

// Player is one row of fifa_data.csv.
type Player struct {
	ID            int
	Name          string
	Age           int
	Nationality   string
	NatKey        string // folded nationality for matching
	Overall       int
	Potential     int
	Club          string
	ClubKey       string // folded club name for substring matching
	Position      string // FIFA position code (ST, GK, CDM, ...)
	PosGroup      string // Goalkeeper / Defender / Midfielder / Forward
	JerseyNum     string
	Height        string
	Weight        string
	Value         string
	Wage          string
	PrefFoot      string
	WorkRate      string
	SkillMoves    string
	WeakFoot      int
	IntReputation int
	Joined        string
	ContractUntil string
	Skills        map[string]int // Crossing, Finishing, Dribbling, ... ("88+2" → 88)
}

// TeamInfo aggregates what the corpus knows about one canonical team.
type TeamInfo struct {
	Base         string         // canonical base key
	DisplayName  string         // most frequent raw spelling in the corpus
	States       map[string]int // state qualifiers seen, with counts
	Matches      int            // appearances as home or away
	GoalsFor     int            // valid-goal matches only
	GoalsAgainst int
	FirstSeen    time.Time
	LastSeen     time.Time
	Comps        map[string]int // competition → appearances
}

// FileStats records per-file load results.
type FileStats struct {
	File     string
	Rows     int // data rows read
	Kept     int // rows turned into Match/Player records
	Impaired int // rows kept but with unparseable goals or dates
}
