package mcpserver

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"

	"brazilian-soccer-mcp/store"
)

// ---------------------------------------------------------------------------
// Argument helpers (MCP clients may send numbers as strings, etc.)
// ---------------------------------------------------------------------------

func argStr(args map[string]any, key string) string {
	v, ok := args[key]
	if !ok || v == nil {
		return ""
	}
	if s, ok := v.(string); ok {
		return strings.TrimSpace(s)
	}
	return fmt.Sprint(v)
}

func argInt(args map[string]any, key string) int {
	v, ok := args[key]
	if !ok || v == nil {
		return 0
	}
	switch n := v.(type) {
	case float64:
		return int(n)
	case int:
		return n
	case json.Number:
		i, _ := n.Int64()
		return int(i)
	case string:
		i, err := strconv.Atoi(strings.TrimSpace(n))
		if err != nil {
			f, ferr := strconv.ParseFloat(strings.TrimSpace(n), 64)
			if ferr != nil {
				return 0
			}
			return int(f)
		}
		return i
	}
	return 0
}

func argStrSlice(args map[string]any, key string) []string {
	v, ok := args[key]
	if !ok {
		return nil
	}
	switch list := v.(type) {
	case []string:
		return list
	case []any:
		out := make([]string, 0, len(list))
		for _, item := range list {
			if s, ok := item.(string); ok {
				out = append(out, s)
			} else if item != nil {
				out = append(out, fmt.Sprint(item))
			}
		}
		return out
	default:
		if s, ok := v.(string); ok && s != "" {
			return []string{s}
		}
	}
	return nil
}

func requireStr(args map[string]any, key string) (string, error) {
	s := argStr(args, key)
	if s == "" {
		return "", fmt.Errorf("missing required argument %q", key)
	}
	return s, nil
}

// ---------------------------------------------------------------------------
// Schema helpers
// ---------------------------------------------------------------------------

func strProp(desc string, enum ...string) map[string]any {
	p := map[string]any{"type": "string", "description": desc}
	if len(enum) > 0 {
		p["enum"] = enum
	}
	return p
}

func intProp(desc string) map[string]any {
	return map[string]any{"type": "integer", "description": desc}
}

func schema(props map[string]any, required ...string) map[string]any {
	o := map[string]any{"type": "object", "properties": props}
	if len(required) > 0 {
		o["required"] = required
	}
	return o
}

// validateDatasetArg errors when a dataset filter names an unknown source.
func validateDatasetArg(dataset string) error {
	if dataset == "" {
		return nil
	}
	if _, err := store.ResolveDataset("", dataset); err != nil {
		return err
	}
	return nil
}

// ---------------------------------------------------------------------------
// Tool definitions
// ---------------------------------------------------------------------------

func defineTools(st *store.Store) []Tool {
	return []Tool{
		{
			Name:        "list_datasets",
			Description: "List the loaded datasets (CSV files), their competitions, season coverage, row counts and data-quality notes. Call this first to discover what is available.",
			InputSchema: schema(map[string]any{}),
			Run: func(args map[string]any) (any, error) {
				return map[string]any{
					"datasets": st.Datasets,
					"totals": map[string]any{
						"matches": len(st.Matches),
						"players": len(st.Players),
					},
					"note": "The five match datasets overlap partially (e.g. Brasileirão 2012-2019 appears in " +
						"'brasileirao', 'br_football' and 'historico'). Aggregated tools (standings, statistics) " +
						"should restrict to one dataset via the dataset parameter to avoid double counting.",
				}, nil
			},
		},
		{
			Name:        "search_matches",
			Description: "Search matches by team (home, away or either), opponent, competition, dataset, season, date range, round, stage and venue. Returns matches newest-first with date, competition, season/round/stage, teams and scores (null when the match was never played or recorded).",
			InputSchema: schema(map[string]any{
				"team":        strProp("Club name in any dataset convention, e.g. 'Palmeiras', 'Palmeiras-SP', 'São Paulo'."),
				"opponent":    strProp("Opponent club; narrows to matches between team and opponent (use with team)."),
				"competition": strProp("Competition filter, e.g. 'Brasileirão', 'Serie A', 'Copa do Brasil', 'Libertadores', 'Série B', 'Série C'."),
				"dataset":     strProp("Restrict to one dataset id (see list_datasets), e.g. 'brasileirao', 'copa_do_brasil', 'libertadores', 'br_football', 'historico'."),
				"season":      intProp("Season/year, e.g. 2019."),
				"date_from":   strProp("Inclusive start date, ISO 'YYYY-MM-DD'."),
				"date_to":     strProp("Inclusive end date, ISO 'YYYY-MM-DD'."),
				"venue":       strProp("Restrict to team's home or away matches.", "home", "away"),
				"round":       strProp("Round, exact match (case-insensitive), e.g. '22'; Copa do Brasil final = '8'."),
				"stage":       strProp("Tournament stage, exact match (Libertadores), e.g. 'final', 'semifinals', 'group stage'."),
				"limit":       intProp("Maximum matches to return (default 50, max 500)."),
			}),
			Run: func(args map[string]any) (any, error) {
				f := store.MatchFilter{
					Team:        argStr(args, "team"),
					Opponent:    argStr(args, "opponent"),
					Competition: argStr(args, "competition"),
					Dataset:     argStr(args, "dataset"),
					Season:      argInt(args, "season"),
					DateFrom:    argStr(args, "date_from"),
					DateTo:      argStr(args, "date_to"),
					Venue:       argStr(args, "venue"),
					Round:       argStr(args, "round"),
					Stage:       argStr(args, "stage"),
					Limit:       argInt(args, "limit"),
				}
				if err := validateDatasetArg(f.Dataset); err != nil {
					return nil, err
				}
				matches, total := st.SearchMatches(f)
				result := map[string]any{
					"count":    total,
					"returned": len(matches),
					"matches":  matches,
				}
				var notes []string
				if total > len(matches) {
					notes = append(notes, fmt.Sprintf(
						"showing %d of %d matching matches; raise 'limit' (max 500) for more", len(matches), total))
				}
				if f.Dataset == "" && total > 0 {
					seen := map[string]bool{}
					for _, m := range matches {
						seen[m.Dataset] = true
					}
					if len(seen) > 1 {
						notes = append(notes, "results span multiple overlapping datasets; pass 'dataset' to restrict to one source")
					}
				}
				if total == 0 {
					notes = append(notes, "no matches found; check team spelling (list_teams can enumerate clubs) or filters")
				}
				if len(notes) > 0 {
					result["note"] = strings.Join(notes, "; ")
				}
				return result, nil
			},
		},
		{
			Name:        "team_stats",
			Description: "Win/draw/loss record and goals for a club, optionally restricted by competition, dataset, season and venue (home/away). Includes per-competition and per-season breakdowns. Matches without recorded scores are excluded and reported in skipped_no_score.",
			InputSchema: schema(map[string]any{
				"team":        strProp("Club name in any convention, e.g. 'Corinthians'."),
				"competition": strProp("Optional competition filter."),
				"dataset":     strProp("Optional dataset id filter."),
				"season":      intProp("Optional season/year."),
				"venue":       strProp("Restrict to home or away matches.", "home", "away"),
			}, "team"),
			Run: func(args map[string]any) (any, error) {
				q := store.TeamStatsQuery{
					Team:        argStr(args, "team"),
					Competition: argStr(args, "competition"),
					Dataset:     argStr(args, "dataset"),
					Season:      argInt(args, "season"),
					Venue:       argStr(args, "venue"),
				}
				if err := validateDatasetArg(q.Dataset); err != nil {
					return nil, err
				}
				res, err := st.TeamStats(q)
				if err != nil {
					return nil, err
				}
				result := map[string]any{
					"team":             res.Query.String(),
					"display_name":     st.DisplayName(res.Query),
					"venue":            res.Venue,
					"season":           res.Season,
					"competition":      res.Competition,
					"record":           res.Record,
					"win_rate_pct":     res.Record.WinRatePct(),
					"by_competition":   res.ByCompetition,
					"by_season":        res.BySeason,
					"skipped_no_score": res.SkippedNoScore,
				}
				if res.Record.Matches == 0 {
					result["note"] = "no scored matches found for this team/filter combination"
				} else if res.SkippedNoScore > 0 {
					result["note"] = fmt.Sprintf("%d match(es) without recorded scores were excluded from the record", res.SkippedNoScore)
				}
				return result, nil
			},
		},
		{
			Name:        "head_to_head",
			Description: "Head-to-head record between two clubs (all meetings, optionally per dataset/season) from team_a's perspective, plus the most recent meetings. Answers 'when did X last play Y' via recent_matches[0].",
			InputSchema: schema(map[string]any{
				"team_a":  strProp("First club, e.g. 'Flamengo'."),
				"team_b":  strProp("Second club, e.g. 'Fluminense'."),
				"dataset": strProp("Optional dataset id filter (recommended for exact counts, see list_datasets)."),
				"season":  intProp("Optional season/year."),
				"limit":   intProp("Maximum recent matches to return (default 20, max 200)."),
			}, "team_a", "team_b"),
			Run: func(args map[string]any) (any, error) {
				q := store.H2HQuery{
					TeamA:   argStr(args, "team_a"),
					TeamB:   argStr(args, "team_b"),
					Dataset: argStr(args, "dataset"),
					Season:  argInt(args, "season"),
					Limit:   argInt(args, "limit"),
				}
				if err := validateDatasetArg(q.Dataset); err != nil {
					return nil, err
				}
				res, err := st.HeadToHead(q)
				if err != nil {
					return nil, err
				}
				dispA := st.DisplayName(res.TeamA)
				dispB := st.DisplayName(res.TeamB)
				summary := fmt.Sprintf("%s %d wins, %s %d wins, %d draws in %d match(es)",
					dispA, res.WinsA, dispB, res.WinsB, res.Draws, res.Total)
				result := map[string]any{
					"team_a":                res.TeamA,
					"team_b":                res.TeamB,
					"display_a":             dispA,
					"display_b":             dispB,
					"perspective":           res.Perspective,
					"total_matches":         res.Total,
					"wins_a":                res.WinsA,
					"draws":                 res.Draws,
					"wins_b":                res.WinsB,
					"matches_without_score": res.NoScore,
					"recent_matches":        res.Recent,
					"summary":               summary,
				}
				if res.NoScore > 0 {
					result["note"] = fmt.Sprintf("%d meeting(s) without recorded scores are excluded from the W/D/L counts", res.NoScore)
				}
				return result, nil
			},
		},
		{
			Name:        "standings",
			Description: "Calculate a league table for one competition and season from match results (points = 3 per win). Always computed from a single dataset to avoid mixing overlapping sources; the dataset is inferred from the competition or passed explicitly. Ranking: points, goal difference, goals for, wins.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Competition, default 'Brasileirão Serie A'. Examples: 'Brasileirão', 'Copa do Brasil', 'Libertadores', 'Série B'."),
				"season":      intProp("Season/year, e.g. 2019 (required)."),
				"dataset":     strProp("Optional explicit dataset id; overrides inference."),
			}, "season"),
			Run: func(args map[string]any) (any, error) {
				comp := argStr(args, "competition")
				if comp == "" {
					comp = "Brasileirão Serie A"
				}
				season := argInt(args, "season")
				rows, ds, err := st.Standings(comp, season, argStr(args, "dataset"))
				if err != nil {
					return nil, err
				}
				result := map[string]any{
					"competition":  comp,
					"season":       season,
					"dataset_used": ds,
					"teams":        len(rows),
					"table":        rows,
					"note": "Computed from match results in the '" + ds + "' dataset only. Sources overlap in " +
						"parts of 2012-2019 and are deliberately not merged; matches without scores are excluded.",
				}
				if len(rows) == 0 {
					result["note"] = fmt.Sprintf("no matches found for %s season %d in dataset %s", comp, season, ds)
				}
				return result, nil
			},
		},
		{
			Name:        "compare_seasons",
			Description: "Compare one or more seasons of a competition: match counts, average goals, home/away win rates and the calculated champion plus top-five table per season.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Competition, default 'Brasileirão Serie A'."),
				"seasons":     map[string]any{"type": "array", "items": map[string]any{"type": "integer"}, "description": "Seasons to compare, e.g. [2018, 2019]."},
				"dataset":     strProp("Optional explicit dataset id; overrides inference."),
			}, "seasons"),
			Run: func(args map[string]any) (any, error) {
				comp := argStr(args, "competition")
				if comp == "" {
					comp = "Brasileirão Serie A"
				}
				seasons := argIntSliceSafe(args, "seasons")
				if len(seasons) == 0 {
					return nil, fmt.Errorf("missing required argument \"seasons\" (e.g. [2018, 2019])")
				}
				if len(seasons) > 6 {
					seasons = seasons[:6]
				}
				summaries := make([]store.SeasonSummary, 0, len(seasons))
				usedDS := ""
				for _, season := range seasons {
					sum, err := st.SeasonSummary(comp, season, argStr(args, "dataset"))
					if err != nil {
						return nil, err
					}
					if usedDS == "" {
						usedDS = sum.Dataset
					}
					summaries = append(summaries, sum)
				}
				return map[string]any{
					"competition":  comp,
					"dataset_used": usedDS,
					"seasons":      summaries,
				}, nil
			},
		},
		{
			Name:        "dataset_statistics",
			Description: "Aggregate statistics over a filtered match set: totals, average goals per match, home/draw/away win rates, best home and away records, biggest win, date range and seasons covered. Matches without scores are excluded from rate calculations and reported separately.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Optional competition filter."),
				"dataset":     strProp("Optional dataset id; strongly recommended for interpretable numbers."),
				"season":      intProp("Optional season/year."),
			}),
			Run: func(args map[string]any) (any, error) {
				comp := argStr(args, "competition")
				ds := argStr(args, "dataset")
				if err := validateDatasetArg(ds); err != nil {
					return nil, err
				}
				stats, err := st.AggregateStats(comp, ds, argInt(args, "season"))
				if err != nil {
					return nil, err
				}
				result := map[string]any{
					"filters": map[string]any{
						"competition": comp,
						"dataset":     ds,
						"season":      argInt(args, "season"),
					},
					"statistics": stats,
				}
				var notes []string
				if stats.WithoutScore > 0 {
					notes = append(notes, fmt.Sprintf("%d match(es) without recorded scores excluded from rates", stats.WithoutScore))
				}
				if ds == "" {
					notes = append(notes, "no dataset filter: results mix overlapping sources and may double-count shared fixtures")
				}
				if len(notes) > 0 {
					result["note"] = strings.Join(notes, "; ")
				}
				return result, nil
			},
		},
		{
			Name:        "biggest_wins",
			Description: "List the biggest victories (by goal difference, then total goals, then earliest date) within a competition/dataset/season filter.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Optional competition filter."),
				"dataset":     strProp("Optional dataset id."),
				"season":      intProp("Optional season/year."),
				"limit":       intProp("Number of results (default 10, max 100)."),
			}),
			Run: func(args map[string]any) (any, error) {
				ds := argStr(args, "dataset")
				if err := validateDatasetArg(ds); err != nil {
					return nil, err
				}
				wins := st.BiggestWins(argStr(args, "competition"), ds, argInt(args, "season"), argInt(args, "limit"))
				return map[string]any{
					"count": len(wins),
					"sort":  "goal difference desc, then total goals desc, then date asc",
					"wins":  wins,
				}, nil
			},
		},
		{
			Name:        "list_teams",
			Description: "Enumerate clubs appearing in a filtered match set, with their normalized keys, raw name variants and match counts. Useful before filtering other tools by team.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Optional competition filter."),
				"dataset":     strProp("Optional dataset id."),
				"season":      intProp("Optional season/year."),
			}),
			Run: func(args map[string]any) (any, error) {
				ds := argStr(args, "dataset")
				if err := validateDatasetArg(ds); err != nil {
					return nil, err
				}
				teams := st.ListTeams(argStr(args, "competition"), ds, argInt(args, "season"))
				return map[string]any{
					"count": len(teams),
					"teams": teams,
					"note":  "'matches' counts club appearances (home or away).",
				}, nil
			},
		},
		{
			Name:        "search_players",
			Description: "Search the FIFA player database by name, nationality, club, position or position group, with minimum overall rating and sorting. Club matching is a case/accent-insensitive substring, so 'Santos' also matches 'Santos Laguna' — check the club field of results.",
			InputSchema: schema(map[string]any{
				"name":           strProp("Player name substring, e.g. 'Neymar'."),
				"nationality":    strProp("Nationality, e.g. 'Brazil' (also matches 'Brazilian')."),
				"club":           strProp("Club name substring, e.g. 'Flamengo' or 'Fluminense'."),
				"position":       strProp("Exact FIFA position code, e.g. 'LW', 'ST', 'GK'."),
				"position_group": strProp("Position group.", "forward", "midfielder", "defender", "goalkeeper"),
				"min_overall":    intProp("Minimum overall rating."),
				"sort":           strProp("Sort order.", "overall", "potential", "age", "name"),
				"limit":          intProp("Maximum players to return (default 20, max 500)."),
			}),
			Run: func(args map[string]any) (any, error) {
				f := store.PlayerFilter{
					Name:          argStr(args, "name"),
					Nationality:   argStr(args, "nationality"),
					Club:          argStr(args, "club"),
					Position:      argStr(args, "position"),
					PositionGroup: argStr(args, "position_group"),
					MinOverall:    argInt(args, "min_overall"),
					Sort:          argStr(args, "sort"),
					Limit:         argInt(args, "limit"),
				}
				if f.PositionGroup != "" {
					if _, ok := store.PositionsForGroup(f.PositionGroup); !ok {
						return nil, fmt.Errorf("unknown position_group %q (use forward, midfielder, defender or goalkeeper)", f.PositionGroup)
					}
				}
				players, total := st.SearchPlayers(f)
				result := map[string]any{
					"count":    total,
					"returned": len(players),
					"players":  players,
				}
				if total > len(players) {
					result["note"] = fmt.Sprintf("showing %d of %d players; raise 'limit' (max 500) for more", len(players), total)
				}
				if total == 0 {
					result["note"] = "no players match; the FIFA dataset is a 2019 snapshot and may not contain the person/club"
				}
				return result, nil
			},
		},
		{
			Name:        "club_players",
			Description: "Summarise FIFA players at clubs whose name contains the query: totals, Brazilian count, average ratings, position-group distribution and top players. Reports which club names matched (substring matching can include foreign clubs with similar names).",
			InputSchema: schema(map[string]any{
				"club": strProp("Club name substring, e.g. 'Fluminense', 'Santos', 'Ceará'."),
			}, "club"),
			Run: func(args map[string]any) (any, error) {
				club, err := requireStr(args, "club")
				if err != nil {
					return nil, err
				}
				summary, err := st.ClubPlayersSummary(club)
				if err != nil {
					return nil, err
				}
				if summary["total_players"].(int) > 0 {
					summary["note"] = "club matching is a case/accent-insensitive substring; review club_names for the exact sources matched"
				}
				return summary, nil
			},
		},
		{
			Name:        "top_players",
			Description: "Highest-rated players, optionally filtered by nationality, club, position group or minimum overall rating. Answers 'who are the top Brazilian players?' etc.",
			InputSchema: schema(map[string]any{
				"nationality":    strProp("Nationality filter, e.g. 'Brazil'."),
				"club":           strProp("Club name substring filter."),
				"position_group": strProp("Position group.", "forward", "midfielder", "defender", "goalkeeper"),
				"min_overall":    intProp("Minimum overall rating."),
				"limit":          intProp("Number of players (default 10, max 100)."),
			}),
			Run: func(args map[string]any) (any, error) {
				f := store.PlayerFilter{
					Nationality:   argStr(args, "nationality"),
					Club:          argStr(args, "club"),
					PositionGroup: argStr(args, "position_group"),
					MinOverall:    argInt(args, "min_overall"),
					Sort:          "overall",
					Limit:         argInt(args, "limit"),
				}
				if f.Limit <= 0 {
					f.Limit = 10
				}
				if f.PositionGroup != "" {
					if _, ok := store.PositionsForGroup(f.PositionGroup); !ok {
						return nil, fmt.Errorf("unknown position_group %q", f.PositionGroup)
					}
				}
				players, total := st.SearchPlayers(f)
				result := map[string]any{
					"count":    total,
					"returned": len(players),
					"players":  players,
				}
				if total == 0 {
					result["note"] = "no players match the filters"
				}
				return result, nil
			},
		},
		{
			Name:        "team_overview",
			Description: "Cross-file overview of a club: match record (all competitions, per-competition and per-season breakdowns), competitions played, recent fixtures, and any FIFA players whose club matches the name. Demonstrates combined player+match queries.",
			InputSchema: schema(map[string]any{
				"team":   strProp("Club name in any convention, e.g. 'Palmeiras'."),
				"season": intProp("Optional season to add a single-season record."),
			}, "team"),
			Run: func(args map[string]any) (any, error) {
				team, err := requireStr(args, "team")
				if err != nil {
					return nil, err
				}
				return st.TeamOverview(team, argInt(args, "season"))
			},
		},
	}
}

// argIntSliceSafe parses an integer array argument tolerantly.
func argIntSliceSafe(args map[string]any, key string) []int {
	raw := argStrSlice(args, key)
	out := make([]int, 0, len(raw))
	for _, s := range raw {
		if n, err := strconv.Atoi(strings.TrimSpace(s)); err == nil {
			out = append(out, n)
			continue
		}
		if f, err := strconv.ParseFloat(strings.TrimSpace(s), 64); err == nil {
			out = append(out, int(f))
		}
	}
	return out
}
