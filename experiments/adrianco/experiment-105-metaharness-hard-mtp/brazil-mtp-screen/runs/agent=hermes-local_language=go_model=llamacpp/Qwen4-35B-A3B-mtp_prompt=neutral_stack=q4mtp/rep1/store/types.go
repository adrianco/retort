package store

// Dataset identifiers used by the Dataset and dataset filter parameters.
const (
	DatasetBrasileirao  = "brasileirao"    // Brasileirao_Matches.csv, 2012-2022
	DatasetCopaDoBrasil = "copa_do_brasil" // Brazilian_Cup_Matches.csv, 2012-2021
	DatasetLibertadores = "libertadores"   // Libertadores_Matches.csv, 2013-2022
	DatasetBRFootball   = "br_football"    // BR-Football-Dataset.csv, 2014-2023
	DatasetHistorico    = "historico"      // novo_campeonato_brasileiro.csv, 2003-2019
	DatasetFifa         = "fifa"           // fifa_data.csv (players, not matches)
)

// Competition labels assigned during load.
const (
	CompBrasileirao  = "Brasileirão Serie A"
	CompHistorico    = "Brasileirão"
	CompCopaDoBrasil = "Copa do Brasil"
	CompLibertadores = "Copa Libertadores"
	CompSerieB       = "Série B"
	CompSerieC       = "Série C"
)

// Match is one fixture from any of the five match datasets. Goals are
// pointers because some sources record "NA"/"-" for matches that were
// scheduled but never played or recorded; those matches are returned by
// search but excluded from win/draw/loss and goal statistics.
type Match struct {
	Dataset     string       `json:"dataset"`
	SourceFile  string       `json:"source_file,omitempty"`
	Competition string       `json:"competition"`
	Date        string       `json:"date"` // ISO YYYY-MM-DD, "" when unparseable
	DateTime    string       `json:"date_time,omitempty"`
	Season      int          `json:"season,omitempty"` // 0 = unknown
	Round       string       `json:"round,omitempty"`
	Stage       string       `json:"stage,omitempty"`
	HomeTeam    string       `json:"home_team"`
	AwayTeam    string       `json:"away_team"`
	Home        TeamRef      `json:"home_ref"`
	Away        TeamRef      `json:"away_ref"`
	HomeGoals   *int         `json:"home_goals"`
	AwayGoals   *int         `json:"away_goals"`
	HomeState   string       `json:"home_state,omitempty"`
	AwayState   string       `json:"away_state,omitempty"`
	Venue       string       `json:"venue,omitempty"`
	Extras      *MatchExtras `json:"extras,omitempty"`
}

// MatchExtras carries the extended statistics available only in
// BR-Football-Dataset.csv.
type MatchExtras struct {
	HomeCorners  *int   `json:"home_corners,omitempty"`
	AwayCorners  *int   `json:"away_corners,omitempty"`
	TotalCorners *int   `json:"total_corners,omitempty"`
	HomeShots    *int   `json:"home_shots,omitempty"`
	AwayShots    *int   `json:"away_shots,omitempty"`
	HomeAttacks  *int   `json:"home_attacks,omitempty"`
	AwayAttacks  *int   `json:"away_attacks,omitempty"`
	HTResult     string `json:"ht_result,omitempty"`
	ATResult     string `json:"at_result,omitempty"`
}

// Player is one row of the FIFA player database (subset of columns).
type Player struct {
	ID              string `json:"id,omitempty"`
	Name            string `json:"name"`
	Age             int    `json:"age,omitempty"`
	Nationality     string `json:"nationality,omitempty"`
	Overall         int    `json:"overall"`
	Potential       int    `json:"potential,omitempty"`
	Club            string `json:"club,omitempty"`
	Position        string `json:"position,omitempty"`
	JerseyNumber    string `json:"jersey_number,omitempty"`
	Height          string `json:"height,omitempty"`
	Weight          string `json:"weight,omitempty"`
	PreferredFoot   string `json:"preferred_foot,omitempty"`
	Value           string `json:"value,omitempty"`
	Wage            string `json:"wage,omitempty"`
	Crossing        int    `json:"crossing,omitempty"`
	Finishing       int    `json:"finishing,omitempty"`
	Dribbling       int    `json:"dribbling,omitempty"`
	HeadingAccuracy int    `json:"heading_accuracy,omitempty"`
	ShortPassing    int    `json:"short_passing,omitempty"`
}

// DatasetInfo describes one loaded CSV file.
type DatasetInfo struct {
	ID          string `json:"id"`
	File        string `json:"file"`
	Competition string `json:"competition"`
	Matches     int    `json:"matches"`
	SkippedRows int    `json:"skipped_rows"`
	Seasons     []int  `json:"seasons,omitempty"`
	Notes       string `json:"notes,omitempty"`
}

// Record is a wins/draws/losses plus goals aggregate.
type Record struct {
	Matches      int `json:"matches"`
	Wins         int `json:"wins"`
	Draws        int `json:"draws"`
	Losses       int `json:"losses"`
	GoalsFor     int `json:"goals_for"`
	GoalsAgainst int `json:"goals_against"`
}

// WinRatePct returns the winning percentage rounded to one decimal.
func (r Record) WinRatePct() float64 {
	if r.Matches == 0 {
		return 0
	}
	return round1(float64(r.Wins) / float64(r.Matches) * 100)
}

func round1(f float64) float64 {
	return float64(int64(f*10+0.5)) / 10
}

func round2(f float64) float64 {
	return float64(int64(f*100+0.5)) / 100
}

// TeamStatsQuery filters a team statistics request.
type TeamStatsQuery struct {
	Team        string
	Competition string
	Dataset     string
	Season      int
	Venue       string // "", "home", "away"
}

// TeamStatsResult is the outcome of a team statistics query.
type TeamStatsResult struct {
	Query          TeamRef           `json:"query"`
	Venue          string            `json:"venue,omitempty"`
	Season         int               `json:"season,omitempty"`
	Competition    string            `json:"competition,omitempty"`
	Record         Record            `json:"record"`
	ByCompetition  map[string]Record `json:"by_competition,omitempty"`
	BySeason       []SeasonRecord    `json:"by_season,omitempty"`
	SkippedNoScore int               `json:"skipped_no_score"`
}

// SeasonRecord pairs a season number with a record (used where a
// map[int]... cannot be JSON-marshalled).
type SeasonRecord struct {
	Season int    `json:"season"`
	Record Record `json:"record"`
}

// H2HQuery is a head-to-head request between two clubs.
type H2HQuery struct {
	TeamA   string
	TeamB   string
	Dataset string
	Season  int
	Limit   int
}

// H2HResult reports the head-to-head record from TeamA's perspective.
type H2HResult struct {
	TeamA       TeamRef `json:"team_a"`
	TeamB       TeamRef `json:"team_b"`
	Total       int     `json:"total_matches"`
	WinsA       int     `json:"wins_a"`
	Draws       int     `json:"draws"`
	WinsB       int     `json:"wins_b"`
	NoScore     int     `json:"matches_without_score"`
	Perspective string  `json:"perspective"`
	Recent      []Match `json:"recent_matches"`
}

// MatchFilter is a general match search.
type MatchFilter struct {
	Team        string
	Opponent    string
	Competition string
	Dataset     string
	Season      int
	DateFrom    string // ISO YYYY-MM-DD
	DateTo      string // ISO YYYY-MM-DD
	Venue       string // "", "home", "away"
	Round       string
	Stage       string
	Limit       int
}

// StandingRow is one row of a calculated league table.
type StandingRow struct {
	Rank         int    `json:"rank"`
	Team         string `json:"team"`
	Key          string `json:"key"`
	Qualifier    string `json:"qualifier,omitempty"`
	Played       int    `json:"played"`
	Wins         int    `json:"wins"`
	Draws        int    `json:"draws"`
	Losses       int    `json:"losses"`
	GoalsFor     int    `json:"goals_for"`
	GoalsAgainst int    `json:"goals_against"`
	GoalDiff     int    `json:"goal_diff"`
	Points       int    `json:"points"`
}

// TeamVenueRecord feeds the "best home/away record" statistics.
type TeamVenueRecord struct {
	Team       string  `json:"team"`
	Key        string  `json:"key"`
	Qualifier  string  `json:"qualifier,omitempty"`
	Wins       int     `json:"wins"`
	Games      int     `json:"games"`
	WinRatePct float64 `json:"win_rate_pct"`
}

// AggregateStats describes a filtered set of matches.
type AggregateStats struct {
	TotalMatches         int               `json:"total_matches"`
	WithScore            int               `json:"matches_with_score"`
	WithoutScore         int               `json:"matches_without_score"`
	TotalGoals           int               `json:"total_goals"`
	AverageGoalsPerMatch float64           `json:"average_goals_per_match"`
	HomeWins             int               `json:"home_wins"`
	Draws                int               `json:"draws"`
	AwayWins             int               `json:"away_wins"`
	HomeWinRatePct       float64           `json:"home_win_rate_pct"`
	DrawRatePct          float64           `json:"draw_rate_pct"`
	AwayWinRatePct       float64           `json:"away_win_rate_pct"`
	BestHomeTeams        []TeamVenueRecord `json:"best_home_teams"`
	BestAwayTeams        []TeamVenueRecord `json:"best_away_teams"`
	BiggestWin           *Match            `json:"biggest_win,omitempty"`
	DateFrom             string            `json:"date_from,omitempty"`
	DateTo               string            `json:"date_to,omitempty"`
	Seasons              []int             `json:"seasons,omitempty"`
}

// TeamInfo is one entry of a list-teams result.
type TeamInfo struct {
	Key         string   `json:"key"`
	Qualifier   string   `json:"qualifier,omitempty"`
	DisplayName string   `json:"display_name"`
	Variants    []string `json:"variants,omitempty"`
	Matches     int      `json:"matches"`
}

// SeasonSummary is the per-season aggregate used by compare_seasons.
type SeasonSummary struct {
	Season         int           `json:"season"`
	Competition    string        `json:"competition"`
	Dataset        string        `json:"dataset"`
	Matches        int           `json:"matches"`
	WithScore      int           `json:"matches_with_score"`
	AverageGoals   float64       `json:"average_goals_per_match"`
	HomeWinRatePct float64       `json:"home_win_rate_pct"`
	AwayWinRatePct float64       `json:"away_win_rate_pct"`
	Champion       *StandingRow  `json:"champion,omitempty"`
	Top            []StandingRow `json:"top_five"`
}

// PlayerFilter is a general player search.
type PlayerFilter struct {
	Name          string
	Nationality   string
	Club          string
	Position      string
	PositionGroup string // forward, midfielder, defender, goalkeeper
	MinOverall    int
	Sort          string // overall (default), potential, age, name
	Limit         int
}
