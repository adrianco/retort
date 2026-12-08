package mcpserver

import (
	"context"

	"github.com/modelcontextprotocol/go-sdk/mcp"

	"brazilian-soccer-mcp/internal/query"
)

// Tool input schemas. Field descriptions are picked up by the MCP SDK from
// the `jsonschema` struct tags and exposed to the LLM.

type emptyIn struct{}

type searchMatchesIn struct {
	Team        string `json:"team,omitempty" jsonschema:"team name in any spelling (e.g. Palmeiras, Palmeiras-SP, Sao Paulo); matches home or away games"`
	HomeTeam    string `json:"home_team,omitempty" jsonschema:"only matches where this team is at home"`
	AwayTeam    string `json:"away_team,omitempty" jsonschema:"only matches where this team is away"`
	Competition string `json:"competition,omitempty" jsonschema:"competition name, e.g. Brasileirao, Copa do Brasil, Libertadores, Serie A, Serie B, Serie C"`
	Season      int    `json:"season,omitempty" jsonschema:"season year, e.g. 2019; 0 or omitted means any season"`
	DateFrom    string `json:"date_from,omitempty" jsonschema:"inclusive start date, format YYYY-MM-DD"`
	DateTo      string `json:"date_to,omitempty" jsonschema:"inclusive end date, format YYYY-MM-DD"`
	Source      string `json:"source,omitempty" jsonschema:"restrict to a source file by name substring, e.g. BR-Football or Brasileirao_Matches"`
	Round       string `json:"round,omitempty" jsonschema:"round or stage filter, e.g. 22 or final (final = deepest cup round) or group stage"`
	Rivalry     string `json:"rivalry,omitempty" jsonschema:"restrict to matches of a traditional derby, e.g. fla-flu, grenal, choque-rei (see list_rivalries)"`
	Limit       int    `json:"limit,omitempty" jsonschema:"maximum number of matches to return (default 50, max 500)"`
}

type headToHeadIn struct {
	TeamA       string `json:"team_a" jsonschema:"first team, any spelling (e.g. Flamengo)"`
	TeamB       string `json:"team_b" jsonschema:"second team, any spelling (e.g. Fluminense)"`
	Competition string `json:"competition,omitempty" jsonschema:"optional competition filter"`
	Season      int    `json:"season,omitempty" jsonschema:"optional season year filter"`
	Source      string `json:"source,omitempty" jsonschema:"optional source file name substring"`
	Limit       int    `json:"limit,omitempty" jsonschema:"maximum matches to list (default 50, max 500); the summary always covers all matches"`
}

type teamStatsIn struct {
	Team        string `json:"team" jsonschema:"team name in any spelling (e.g. Corinthians, Sport Club Corinthians Paulista)"`
	Competition string `json:"competition,omitempty" jsonschema:"optional competition filter, e.g. Brasileirao"`
	Season      int    `json:"season,omitempty" jsonschema:"optional season year filter, e.g. 2022"`
	Venue       string `json:"venue,omitempty" jsonschema:"one of: all (default), home, away"`
	Source      string `json:"source,omitempty" jsonschema:"restrict to a source file by name substring, e.g. BR-Football or Brasileirao_Matches"`
}

type standingsIn struct {
	Competition string `json:"competition" jsonschema:"league competition, e.g. Brasileirao (or Serie A), Brasileirao Serie B, Brasileirao Serie C"`
	Season      string `json:"season" jsonschema:"season year as a string, e.g. 2019"`
}

type cupSummaryIn struct {
	Competition string `json:"competition" jsonschema:"cup competition: Copa do Brasil or Libertadores"`
	Season      int    `json:"season,omitempty" jsonschema:"season year; 0 or omitted means the most recent season with data"`
}

type competitionStatsIn struct {
	Competition string `json:"competition,omitempty" jsonschema:"optional competition filter, e.g. Brasileirao"`
	Season      int    `json:"season,omitempty" jsonschema:"optional season year filter"`
	Source      string `json:"source,omitempty" jsonschema:"optional source file name substring"`
}

type compareSeasonsIn struct {
	Competition string `json:"competition" jsonschema:"league competition, e.g. Brasileirao"`
	SeasonA     int    `json:"season_a" jsonschema:"first season year, e.g. 2018"`
	SeasonB     int    `json:"season_b" jsonschema:"second season year, e.g. 2019"`
}

type derbyMatchesIn struct {
	Rivalry string `json:"rivalry,omitempty" jsonschema:"optional derby, e.g. fla-flu or grenal; omit to list all rivalries' matches"`
	Season  int    `json:"season,omitempty" jsonschema:"optional season year filter"`
	Team    string `json:"team,omitempty" jsonschema:"optional: require this club to be one of the two rivals"`
	Limit   int    `json:"limit,omitempty" jsonschema:"maximum matches to return (default 50, max 500)"`
}

type listTeamsIn struct {
	Competition string `json:"competition,omitempty" jsonschema:"optional competition filter"`
	Season      int    `json:"season,omitempty" jsonschema:"optional season year filter"`
	Limit       int    `json:"limit,omitempty" jsonschema:"maximum teams to return (default 100, max 1000)"`
}

type searchPlayersIn struct {
	Name        string `json:"name,omitempty" jsonschema:"player name substring, accent-insensitive (e.g. Neymar, Gabriel Barbosa)"`
	Nationality string `json:"nationality,omitempty" jsonschema:"nationality, e.g. Brazil (also accepts brasileiro/Brazilian)"`
	Club        string `json:"club,omitempty" jsonschema:"club name substring, accent-insensitive (e.g. Flamengo, Atletico Mineiro)"`
	Position    string `json:"position,omitempty" jsonschema:"FIFA position code (ST, GK, CDM, LW...) or group: Goalkeeper, Defender, Midfielder, Forward (also GK/DEF/MID/ATT/FW)"`
	MinOverall  int    `json:"min_overall,omitempty" jsonschema:"minimum overall rating"`
	MaxOverall  int    `json:"max_overall,omitempty" jsonschema:"maximum overall rating"`
	MinAge      int    `json:"min_age,omitempty" jsonschema:"minimum age"`
	MaxAge      int    `json:"max_age,omitempty" jsonschema:"maximum age"`
	SortBy      string `json:"sort_by,omitempty" jsonschema:"sort field: overall (default), potential, name, age, club, nationality"`
	Order       string `json:"order,omitempty" jsonschema:"asc or desc (default desc)"`
	Limit       int    `json:"limit,omitempty" jsonschema:"maximum players to return (default 25, max 200)"`
}

type playerDetailsIn struct {
	Name string `json:"name,omitempty" jsonschema:"player name (substring, accent-insensitive); used when id is not given"`
	ID   int    `json:"id,omitempty" jsonschema:"exact FIFA player ID; takes precedence over name"`
}

type clubProfileIn struct {
	Club string `json:"club" jsonschema:"club name in any spelling (e.g. Gremio, Atletico Mineiro, Flamengo)"`
}

// registerTools adds every MCP tool to the server.
func registerTools(s *mcp.Server, eng *query.Engine) {
	mcp.AddTool(s, &mcp.Tool{
		Name:        "dataset_info",
		Description: "Summarise the loaded Brazilian soccer datasets: files, record counts, seasons, competitions and data-quality caveats. Start here to understand what the server can answer.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, _ emptyIn) (*mcp.CallToolResult, query.DatasetInfoResult, error) {
		res := eng.DatasetInfo()
		return textResult(formatDatasetInfo(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "list_competitions",
		Description: "List the competitions in the dataset (Brasileirão Série A/B/C, Copa do Brasil, Copa Libertadores) with match counts, seasons and source files.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, _ emptyIn) (*mcp.CallToolResult, query.ListCompetitionsResult, error) {
		res := eng.ListCompetitions()
		return textResult(formatListCompetitions(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "list_teams",
		Description: "List canonical team names with match counts and the name variants/states seen in the data. Use to discover how a club is spelled in the datasets.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in listTeamsIn) (*mcp.CallToolResult, query.ListTeamsResult, error) {
		res := eng.ListTeams(in.Competition, in.Season, in.Limit)
		return textResult(formatListTeams(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "search_matches",
		Description: "Find matches by team (home, away or either), competition, season, date range, source file, round and derby. Returns dates, scores and competition for each match, most recent first.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in searchMatchesIn) (*mcp.CallToolResult, query.SearchMatchesResult, error) {
		res := eng.SearchMatches(query.SearchMatchesParams{
			Team: in.Team, HomeTeam: in.HomeTeam, AwayTeam: in.AwayTeam,
			Competition: in.Competition, Season: in.Season,
			DateFrom: in.DateFrom, DateTo: in.DateTo,
			Source: in.Source, Round: in.Round, Rivalry: in.Rivalry, Limit: in.Limit,
		})
		return textResult(formatSearchMatches(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "head_to_head",
		Description: "Compare two teams head-to-head: every match between them plus a win/draw/loss and goals summary. Example: Flamengo vs Fluminense.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in headToHeadIn) (*mcp.CallToolResult, query.H2HResult, error) {
		res, err := eng.HeadToHead(query.H2HParams{
			TeamA: in.TeamA, TeamB: in.TeamB, Competition: in.Competition,
			Season: in.Season, Source: in.Source, Limit: in.Limit,
		})
		if err != nil {
			return nil, query.H2HResult{}, err
		}
		return textResult(formatH2H(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "team_stats",
		Description: "Team record: matches, wins/draws/losses, goals for/against, win rate, home/away split, breakdown by competition and season, recent form. Filterable by competition, season and venue.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in teamStatsIn) (*mcp.CallToolResult, query.TeamStatsResult, error) {
		res, err := eng.TeamStats(query.TeamStatsParams{
			Team: in.Team, Competition: in.Competition, Season: in.Season, Venue: in.Venue, Source: in.Source,
		})
		if err != nil {
			return nil, query.TeamStatsResult{}, err
		}
		return textResult(formatTeamStats(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "league_standings",
		Description: "League table for a competition and season, calculated from match results (3 points per win). Answers e.g. 'Who won the 2019 Brasileirão?'. For knockout cups use cup_summary instead.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in standingsIn) (*mcp.CallToolResult, query.StandingsResult, error) {
		res, err := eng.Standings(in.Competition, in.Season)
		if err != nil {
			return nil, query.StandingsResult{}, err
		}
		return textResult(formatStandings(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "cup_summary",
		Description: "Round/stage structure of a knockout competition (Copa do Brasil, Libertadores) for a season: phases, fixtures in the final, and champion when determinable. Example: 'Show the 2018 Copa Libertadores'.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in cupSummaryIn) (*mcp.CallToolResult, query.CupSummaryResult, error) {
		res, err := eng.CupSummary(in.Competition, in.Season)
		if err != nil {
			return nil, query.CupSummaryResult{}, err
		}
		return textResult(formatCupSummary(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "competition_stats",
		Description: "Aggregate statistics for a competition and/or season: average goals per match, home/draw/away win rates, biggest wins, highest-scoring matches, top scoring teams, and the best home/away records (answers 'which team has the best home record?').",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in competitionStatsIn) (*mcp.CallToolResult, query.CompetitionStatsResult, error) {
		res, err := eng.CompetitionStats(query.CompetitionStatsParams{
			Competition: in.Competition, Season: in.Season, Source: in.Source,
		})
		if err != nil {
			return nil, query.CompetitionStatsResult{}, err
		}
		return textResult(formatCompetitionStats(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "compare_seasons",
		Description: "Compare two seasons of a league competition: match counts, goals averages, win rates, champion and top teams for each season.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in compareSeasonsIn) (*mcp.CallToolResult, query.CompareSeasonsResult, error) {
		res, err := eng.CompareSeasons(in.Competition, in.SeasonA, in.SeasonB)
		if err != nil {
			return nil, query.CompareSeasonsResult{}, err
		}
		return textResult(formatCompareSeasons(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "derby_matches",
		Description: "Find matches between traditional Brazilian rivals (derbies): Fla-Flu, Clássico dos Milhões, Choque-Rei, Grenal and more. Example: 'Show me all derbies in 2023'.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in derbyMatchesIn) (*mcp.CallToolResult, query.DerbyMatchesResult, error) {
		res := eng.DerbyMatches(query.DerbyMatchesParams{
			Rivalry: in.Rivalry, Season: in.Season, Team: in.Team, Limit: in.Limit,
		})
		return textResult(formatDerbyMatches(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "list_rivalries",
		Description: "List the traditional Brazilian rivalries (derbies) the server knows, with the number of matches between each pair in the dataset.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, _ emptyIn) (*mcp.CallToolResult, []query.Rivalry, error) {
		res := eng.ListRivalries()
		return textResult(formatListRivalries(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "search_players",
		Description: "Search the FIFA player database by name, nationality, club, position (code or group: Goalkeeper/Defender/Midfielder/Forward), age and rating. Sortable and rankable.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in searchPlayersIn) (*mcp.CallToolResult, query.PlayerSearchResult, error) {
		res := eng.SearchPlayers(query.PlayerSearchParams{
			Name: in.Name, Nationality: in.Nationality, Club: in.Club, Position: in.Position,
			MinOverall: in.MinOverall, MaxOverall: in.MaxOverall,
			MinAge: in.MinAge, MaxAge: in.MaxAge,
			SortBy: in.SortBy, Order: in.Order, Limit: in.Limit,
		})
		return textResult(formatPlayerSearch(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "player_details",
		Description: "Full attribute record for one player (by name or FIFA ID): physical attributes, work rate, value and all skill ratings. Example: 'Who is Gabriel Barbosa?'.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in playerDetailsIn) (*mcp.CallToolResult, query.PlayerDetailsResult, error) {
		res, err := eng.PlayerDetails(in.Name, in.ID)
		if err != nil {
			return nil, query.PlayerDetailsResult{}, err
		}
		return textResult(formatPlayerDetails(res)), res, nil
	})

	mcp.AddTool(s, &mcp.Tool{
		Name:        "club_profile",
		Description: "Cross-file club overview: FIFA players at the club (count, average rating, top players) combined with the club's match record and recent matches in the Brazilian competitions.",
	}, func(_ context.Context, _ *mcp.CallToolRequest, in clubProfileIn) (*mcp.CallToolResult, query.ClubProfileResult, error) {
		res, err := eng.ClubProfile(in.Club)
		if err != nil {
			return nil, query.ClubProfileResult{}, err
		}
		return textResult(formatClubProfile(res)), res, nil
	})
}

// textResult wraps formatted text as the tool's human-readable content.
// The structured output value is attached separately by the SDK.
func textResult(text string) *mcp.CallToolResult {
	return &mcp.CallToolResult{
		Content: []mcp.Content{&mcp.TextContent{Text: text}},
	}
}
