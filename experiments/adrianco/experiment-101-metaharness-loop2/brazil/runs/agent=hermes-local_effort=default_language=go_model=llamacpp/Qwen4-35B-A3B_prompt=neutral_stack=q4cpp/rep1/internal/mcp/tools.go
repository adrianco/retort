package mcp

import (
	"fmt"
	"sort"
	"strings"

	"brazilian-soccer-mcp/internal/store"
)

// toolError marks a tool-level failure (returned as isError results).
type toolError struct{ Message string }

func (e *toolError) Error() string { return e.Message }

func errf(format string, a ...any) *toolError {
	return &toolError{Message: fmt.Sprintf(format, a...)}
}

// ---- argument helpers (tolerant of string/number JSON types) ----

func argString(m map[string]any, key string) string {
	v, ok := m[key]
	if !ok || v == nil {
		return ""
	}
	switch t := v.(type) {
	case string:
		return strings.TrimSpace(t)
	case float64:
		return strings.TrimSpace(fmt.Sprint(int64(t)))
	default:
		return strings.TrimSpace(fmt.Sprint(v))
	}
}

func argInt(m map[string]any, key string) (int, error) {
	v, ok := m[key]
	if !ok || v == nil {
		return 0, nil
	}
	switch t := v.(type) {
	case float64:
		return int(t), nil
	case int:
		return t, nil
	case int64:
		return int(t), nil
	case string:
		s := strings.TrimSpace(t)
		if s == "" {
			return 0, nil
		}
		var n int
		if _, err := fmt.Sscanf(s, "%d", &n); err != nil {
			return 0, fmt.Errorf("invalid integer for %q: %q", key, s)
		}
		return n, nil
	case bool:
		return 0, fmt.Errorf("invalid boolean for %q", key)
	default:
		return 0, fmt.Errorf("invalid type for %q", key)
	}
}

func argBool(m map[string]any, key string) bool {
	v, ok := m[key]
	if !ok || v == nil {
		return false
	}
	switch t := v.(type) {
	case bool:
		return t
	case string:
		s := strings.ToLower(strings.TrimSpace(t))
		return s == "true" || s == "1" || s == "yes"
	case float64:
		return t != 0
	}
	return false
}

func reqString(m map[string]any, key, toolName string) (string, *toolError) {
	s := argString(m, key)
	if s == "" {
		return "", errf("%s requires a %q argument", toolName, key)
	}
	return s, nil
}

func optionalInt(m map[string]any, key string) (int, *toolError) {
	n, err := argInt(m, key)
	if err != nil {
		return 0, errf("%v", err)
	}
	return n, nil
}

// ---- schema builders ----

func strProp(desc string) map[string]any {
	return map[string]any{"type": "string", "description": desc}
}

func intProp(desc string) map[string]any {
	return map[string]any{"type": "integer", "description": desc}
}

func boolProp(desc string) map[string]any {
	return map[string]any{"type": "boolean", "description": desc}
}

func schema(props map[string]any, required ...string) map[string]any {
	s := map[string]any{"type": "object", "properties": props}
	if len(required) > 0 {
		req := make([]any, len(required))
		for i, r := range required {
			req[i] = r
		}
		s["required"] = req
	}
	return s
}

// toolHandler executes one tool and returns formatted text.
type toolHandler func(st *store.Store, args map[string]any) (string, *toolError)

var toolHandlers = map[string]toolHandler{
	"search_matches":     toolSearchMatches,
	"get_team_record":    toolGetTeamRecord,
	"head_to_head":       toolHeadToHead,
	"get_standings":      toolGetStandings,
	"search_players":     toolSearchPlayers,
	"get_team_overview":  toolGetTeamOverview,
	"get_league_summary": toolGetLeagueSummary,
	"list_competitions":  toolListCompetitions,
	"get_relationships":  toolGetRelationships,
	"get_derbies":        toolGetDerbies,
}

// ToolNames returns the registered tool names in a stable order.
func ToolNames() []string {
	return []string{
		"search_matches", "get_team_record", "head_to_head", "get_standings",
		"search_players", "get_team_overview", "get_league_summary",
		"list_competitions", "get_relationships", "get_derbies",
	}
}

// ToolDefs returns the tools/list definitions.
func ToolDefs() []ToolDef {
	return []ToolDef{
		{
			Name: "search_matches",
			Description: "Search matches across all datasets (Brasileirão 2003-2023, Copa do Brasil, " +
				"Copa Libertadores, Série B, Série C). Filter by team (either side), home/away team, " +
				"competition, season, date range, round/stage, or finals only. Team names are normalized " +
				"(\"Palmeiras-SP\", \"Palmeiras\" and full names all match). Results are newest-first.",
			InputSchema: schema(map[string]any{
				"team":        strProp("Team name; matches home or away fixtures (e.g. \"Palmeiras\", \"Flamengo-RJ\")"),
				"home_team":   strProp("Require this team to be the home side"),
				"away_team":   strProp("Require this team to be the away side"),
				"competition": strProp("Competition name, e.g. \"Brasileirao\", \"Copa do Brasil\", \"Libertadores\", \"Serie B\""),
				"season":      intProp("Season year, e.g. 2023"),
				"date_from":   strProp("Inclusive start date (YYYY-MM-DD or DD/MM/YYYY)"),
				"date_to":     strProp("Inclusive end date (YYYY-MM-DD or DD/MM/YYYY)"),
				"final_only":  boolProp("Only finals (cup: highest round of the season; Libertadores: stage=final)"),
				"round":       strProp("Exact round filter, e.g. \"22\" or \"8\""),
				"stage":       strProp("Libertadores stage, e.g. \"group stage\", \"semifinals\", \"final\""),
				"limit":       intProp("Maximum results (default 25, max 500)"),
				"order":       strProp("\"desc\" (newest first, default) or \"asc\""),
			}),
		},
		{
			Name: "get_team_record",
			Description: "Win/draw/loss record, goals for/against and win rate for a team, optionally " +
				"restricted to a season, competition, or home/away scope. Unplayed fixtures are reported separately.",
			InputSchema: schema(map[string]any{
				"team":        strProp("Team name (required)"),
				"season":      intProp("Season year, e.g. 2022"),
				"competition": strProp("Competition name, e.g. \"Brasileirao\""),
				"scope":       strProp("\"all\" (default), \"home\" or \"away\""),
			}, "team"),
		},
		{
			Name: "head_to_head",
			Description: "All matches between two teams (either order), newest first, with aggregate " +
				"win/draw counts, goals, last meeting date and competitions involved.",
			InputSchema: schema(map[string]any{
				"team_a":      strProp("First team (required)"),
				"team_b":      strProp("Second team (required)"),
				"competition": strProp("Optional competition filter"),
				"limit":       intProp("Maximum matches to list (default 25)"),
			}, "team_a", "team_b"),
		},
		{
			Name: "get_standings",
			Description: "League standings calculated from match results (points, W/D/L, GF/GA, Brazilian " +
				"tie-breakers) for league competitions, or stage/final/champion summary for knockout " +
				"competitions. Defaults: competition=Brasileirão, season=latest available. Includes " +
				"champion and relegation context.",
			InputSchema: schema(map[string]any{
				"competition": strProp("Competition name (default \"Brasileirao\")"),
				"season":      intProp("Season year (default: latest with data)"),
			}),
		},
		{
			Name: "search_players",
			Description: "Search the FIFA player database (18k+ players). Filter by name substring, " +
				"nationality (e.g. \"Brazil\"), club (normalized — works for Brazilian clubs present in " +
				"the data), position code or role group (forward/midfielder/defender/goalkeeper), minimum " +
				"overall rating. Sorted by overall by default.",
			InputSchema: schema(map[string]any{
				"name":        strProp("Player name substring, e.g. \"Neymar\""),
				"nationality": strProp("Nationality, e.g. \"Brazil\" or \"brazilian\""),
				"club":        strProp("Club name, e.g. \"Santos\", \"Atlético Mineiro\", \"Flamengo\""),
				"position":    strProp("Position code (\"LW\", \"GK\") or role group (\"forward\", \"midfielder\", \"defender\", \"goalkeeper\")"),
				"min_overall": intProp("Minimum overall rating"),
				"sort_by":     strProp("\"overall\" (default), \"potential\", \"name\", \"age\", \"club\""),
				"limit":       intProp("Maximum results (default 15, max 200)"),
			}),
		},
		{
			Name: "get_team_overview",
			Description: "Cross-file team profile: all-time record, competitions played with match counts, " +
				"most frequent opponents, and FIFA-database players at the club (links match data to player data).",
			InputSchema: schema(map[string]any{
				"team": strProp("Team name (required)"),
			}, "team"),
		},
		{
			Name: "get_league_summary",
			Description: "Aggregate statistics: matches, total and average goals per match, home win rate, " +
				"top attacks, best home/away records and biggest wins. Optionally filter by competition, " +
				"season and/or team (a team filter adds a season-by-season trend for that team).",
			InputSchema: schema(map[string]any{
				"competition": strProp("Competition name (default: all competitions)"),
				"season":      intProp("Season year (default: all seasons)"),
				"team":        strProp("Team name (optional)"),
			}),
		},
		{
			Name: "list_competitions",
			Description: "Data coverage: every competition with match counts, season range and source files, " +
				"plus per-file row counts.",
			InputSchema: schema(map[string]any{}),
		},
		{
			Name: "get_relationships",
			Description: "Knowledge-graph neighborhood of an entity. Teams: competitions played (with match " +
				"counts), most frequent opponents, players at the club. Players: club, nationality, rating, " +
				"and top-rated teammates. Entity can be a team name or a player name/FIFA ID.",
			InputSchema: schema(map[string]any{
				"entity": strProp("Team name, player name, or FIFA player ID (required)"),
			}, "entity"),
		},
		{
			Name: "get_derbies",
			Description: "Matches between traditional Brazilian rivals (Fla-Flu, Clássico dos Milhões, " +
				"Gre-Nal, São Paulo derbies, Ba-Vi and more), newest first, grouped by rivalry.",
			InputSchema: schema(map[string]any{
				"season":      intProp("Season year (default: all seasons)"),
				"competition": strProp("Optional competition filter"),
				"limit":       intProp("Maximum results (default 30)"),
			}),
		},
	}
}

// ---- handlers ----

func toolSearchMatches(st *store.Store, args map[string]any) (string, *toolError) {
	limit, terr := optionalInt(args, "limit")
	if terr != nil {
		return "", terr
	}
	season, terr := optionalInt(args, "season")
	if terr != nil {
		return "", terr
	}
	f := store.MatchFilter{
		Team:        argString(args, "team"),
		HomeTeam:    argString(args, "home_team"),
		AwayTeam:    argString(args, "away_team"),
		Competition: argString(args, "competition"),
		Season:      season,
		FinalOnly:   argBool(args, "final_only"),
		Round:       argString(args, "round"),
		Stage:       argString(args, "stage"),
		Order:       argString(args, "order"),
		Limit:       limit,
	}
	if f.Limit <= 0 {
		f.Limit = 25
	}
	for _, key := range []string{"date_from", "date_to"} {
		s := argString(args, key)
		if s == "" {
			continue
		}
		t, ok := store.ParseDate(s)
		if !ok {
			return "", errf("invalid %s date %q (use YYYY-MM-DD or DD/MM/YYYY)", key, s)
		}
		if key == "date_from" {
			f.DateFrom = t
		} else {
			f.DateTo = t
		}
	}
	matches, total, err := st.SearchMatches(f)
	if err != nil {
		return "", errf("%v", err)
	}
	header := describeMatchFilter(f, total)
	return st.FormatMatchList(matches, total, f.Limit, header), nil
}

func describeMatchFilter(f store.MatchFilter, total int) string {
	var parts []string
	if f.Team != "" {
		parts = append(parts, fmt.Sprintf("team %q", f.Team))
	}
	if f.HomeTeam != "" {
		parts = append(parts, fmt.Sprintf("home %q", f.HomeTeam))
	}
	if f.AwayTeam != "" {
		parts = append(parts, fmt.Sprintf("away %q", f.AwayTeam))
	}
	if f.Competition != "" {
		parts = append(parts, fmt.Sprintf("competition %q", f.Competition))
	}
	if f.Season > 0 {
		parts = append(parts, fmt.Sprint(f.Season))
	}
	if !f.DateFrom.IsZero() {
		parts = append(parts, "from "+f.DateFrom.Format("2006-01-02"))
	}
	if !f.DateTo.IsZero() {
		parts = append(parts, "to "+f.DateTo.Format("2006-01-02"))
	}
	if f.FinalOnly {
		parts = append(parts, "finals only")
	}
	if f.Round != "" {
		parts = append(parts, "round "+f.Round)
	}
	if f.Stage != "" {
		parts = append(parts, "stage "+f.Stage)
	}
	desc := strings.Join(parts, ", ")
	if desc == "" {
		desc = "all matches"
	}
	return fmt.Sprintf("Matches (%s): %d found", desc, total)
}

func toolGetTeamRecord(st *store.Store, args map[string]any) (string, *toolError) {
	team, terr := reqString(args, "team", "get_team_record")
	if terr != nil {
		return "", terr
	}
	season, terr := optionalInt(args, "season")
	if terr != nil {
		return "", terr
	}
	comp := argString(args, "competition")
	scope := strings.ToLower(argString(args, "scope"))
	if scope == "" {
		scope = "all"
	}
	rec, err := st.TeamRecord(team, season, comp)
	if err != nil {
		return "", errf("%v", err)
	}
	label := ""
	if season > 0 {
		label += fmt.Sprintf(" (%d", season)
		if comp != "" {
			c, _ := store.NormalizeCompetition(comp)
			label += " " + c
		}
		label += ")"
	} else if comp != "" {
		c, _ := store.NormalizeCompetition(comp)
		label = fmt.Sprintf(" (%s, all seasons)", c)
	}
	switch scope {
	case "home":
		return fmt.Sprintf("%s home record%s:\n- Matches: %d\n- Wins: %d, Draws: %d, Losses: %d\n- Goals For: %d, Goals Against: %d\n- Win rate: %.1f%%\n",
			rec.Team, label, rec.HomeMatches, rec.HomeWins, rec.HomeDraws, rec.HomeLosses,
			rec.HomeGF, rec.HomeGA, winRate(rec.HomeWins, rec.HomeMatches)), nil
	case "away":
		return fmt.Sprintf("%s away record%s:\n- Matches: %d\n- Wins: %d, Draws: %d, Losses: %d\n- Goals For: %d, Goals Against: %d\n- Win rate: %.1f%%\n",
			rec.Team, label, rec.AwayMatches, rec.AwayWins, rec.AwayDraws, rec.AwayLosses,
			rec.AwayGF, rec.AwayGA, winRate(rec.AwayWins, rec.AwayMatches)), nil
	default:
		return store.FormatRecord(rec, label), nil
	}
}

func winRate(wins, matches int) float64 {
	if matches == 0 {
		return 0
	}
	return 100 * float64(wins) / float64(matches)
}

func toolHeadToHead(st *store.Store, args map[string]any) (string, *toolError) {
	a, terr := reqString(args, "team_a", "head_to_head")
	if terr != nil {
		return "", terr
	}
	b, terr := reqString(args, "team_b", "head_to_head")
	if terr != nil {
		return "", terr
	}
	limit, terr := optionalInt(args, "limit")
	if terr != nil {
		return "", terr
	}
	if limit <= 0 {
		limit = 25
	}
	h, err := st.HeadToHead(a, b, argString(args, "competition"), limit)
	if err != nil {
		return "", errf("%v", err)
	}
	return st.FormatH2H(h), nil
}

func toolGetStandings(st *store.Store, args map[string]any) (string, *toolError) {
	season, terr := optionalInt(args, "season")
	if terr != nil {
		return "", terr
	}
	res, err := st.GetSeasonResult(argString(args, "competition"), season)
	if err != nil {
		return "", errf("%v", err)
	}
	if res.Kind == "league" {
		return store.FormatTable(res.Table), nil
	}
	return st.FormatCupResult(res.Cup), nil
}

func toolSearchPlayers(st *store.Store, args map[string]any) (string, *toolError) {
	limit, terr := optionalInt(args, "limit")
	if terr != nil {
		return "", terr
	}
	minOverall, terr := optionalInt(args, "min_overall")
	if terr != nil {
		return "", terr
	}
	f := store.PlayerFilter{
		Name:        argString(args, "name"),
		Nationality: argString(args, "nationality"),
		Club:        argString(args, "club"),
		Position:    argString(args, "position"),
		MinOverall:  minOverall,
		SortBy:      argString(args, "sort_by"),
		Limit:       limit,
	}
	players, total, err := st.SearchPlayers(f)
	if err != nil {
		return "", errf("%v", err)
	}
	var desc []string
	if f.Name != "" {
		desc = append(desc, fmt.Sprintf("name contains %q", f.Name))
	}
	if f.Nationality != "" {
		desc = append(desc, fmt.Sprintf("nationality %q", f.Nationality))
	}
	if f.Club != "" {
		desc = append(desc, fmt.Sprintf("club %q", f.Club))
	}
	if f.Position != "" {
		desc = append(desc, fmt.Sprintf("position %q", f.Position))
	}
	if f.MinOverall > 0 {
		desc = append(desc, fmt.Sprintf("min overall %d", f.MinOverall))
	}
	filterDesc := "Players"
	if len(desc) > 0 {
		filterDesc = "Players (" + strings.Join(desc, ", ") + ")"
	}
	out := store.FormatPlayerList(players, total, effLimit(f.Limit, 15, 200), filterDesc)
	if total == 0 && f.Club != "" {
		out += clubSuggestion(st, f.Club)
	}
	// Spec example: a Brazilian-player search also reports the club-level
	// aggregate ("Brazilian players at Brazilian clubs").
	if strings.Contains(strings.ToLower(f.Nationality), "brazil") {
		clubs := st.BrazilianPlayersAtBrazilianClubs()
		if len(clubs) > 0 {
			var agg strings.Builder
			agg.WriteString("\nBrazilian players at Brazilian clubs:\n")
			for i, c := range clubs {
				if i >= 10 {
					break
				}
				fmt.Fprintf(&agg, "- %s: %d players (avg rating: %d)\n", c.Display, c.Players, c.AvgOverall)
			}
			out += agg.String()
		}
	}
	return out, nil
}

func effLimit(given, def, max int) int {
	if given <= 0 {
		return def
	}
	if given > max {
		return max
	}
	return given
}

// clubSuggestion explains empty club results (e.g. Flamengo, which the FIFA
// 19 dataset does not license) and lists Brazilian clubs that are present.
func clubSuggestion(st *store.Store, club string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "\nNote: no FIFA-database players found for club %q. The FIFA 19 dataset only includes "+
		"the Brazilian clubs that were licensed at the time (it omits, e.g., Flamengo, Palmeiras, Corinthians and São Paulo).\n"+
		"Brazilian clubs present in the player data:\n", club)
	clubs := st.BrazilianClubsInFIFA()
	for _, c := range clubs {
		fmt.Fprintf(&b, "- %s: %d players (avg rating: %d)\n", c.Display, c.Players, c.AvgOverall)
	}
	return b.String()
}

func toolGetTeamOverview(st *store.Store, args map[string]any) (string, *toolError) {
	team, terr := reqString(args, "team", "get_team_overview")
	if terr != nil {
		return "", terr
	}
	canon, sugg, err := st.ResolveTeam(team)
	if err != nil {
		return "", errf("%v", suggestSuffix(err, sugg))
	}
	display := st.DisplayTeam(canon)
	var b strings.Builder
	fmt.Fprintf(&b, "%s — team overview\n\n", display)

	rec, err := st.TeamRecord(canon, 0, "")
	if err == nil && rec.Matches > 0 {
		b.WriteString(store.FormatRecord(rec, " (all competitions, all seasons)"))
		b.WriteString("\n")
	}

	// Competitions played.
	type compCount struct {
		name  string
		count int
	}
	counts := make(map[string]int)
	for _, i := range st.TeamMatches(canon) {
		counts[st.Matches[i].Competition]++
	}
	names := make([]string, 0, len(counts))
	for n := range counts {
		names = append(names, n)
	}
	sort.Strings(names)
	b.WriteString("Competitions played:\n")
	for _, n := range names {
		fmt.Fprintf(&b, "- %s: %d matches\n", n, counts[n])
	}

	// Top opponents.
	b.WriteString("\nMost frequent opponents:\n")
	for _, o := range st.TopOpponents(canon, 5) {
		fmt.Fprintf(&b, "- %s: %d meetings\n", o.Team, o.Matches)
	}

	// Cross-file: FIFA players at this club.
	players := st.PlayersAtClub(canon)
	b.WriteString("\nFIFA-database players at this club:\n")
	if len(players) == 0 {
		b.WriteString("- none (club not present in the FIFA 19 player dataset)\n")
	} else {
		sort.Slice(players, func(i, j int) bool {
			if players[i].Overall != players[j].Overall {
				return players[i].Overall > players[j].Overall
			}
			return players[i].Name < players[j].Name
		})
		fmt.Fprintf(&b, "- %d player(s); top rated:\n", len(players))
		for i, p := range players {
			if i >= 5 {
				break
			}
			fmt.Fprintf(&b, "  %d. %s — overall %d, %s, age %d\n", i+1, p.Name, p.Overall, p.Position, p.Age)
		}
	}
	return b.String(), nil
}

func suggestSuffix(err error, sugg []string) string {
	if len(sugg) == 0 {
		return err.Error()
	}
	if len(sugg) > 8 {
		sugg = sugg[:8]
	}
	return fmt.Sprintf("%s (did you mean: %s?)", err.Error(), strings.Join(sugg, ", "))
}

func toolGetLeagueSummary(st *store.Store, args map[string]any) (string, *toolError) {
	season, terr := optionalInt(args, "season")
	if terr != nil {
		return "", terr
	}
	sum, err := st.LeagueSummary(argString(args, "competition"), season, argString(args, "team"))
	if err != nil {
		return "", errf("%v", err)
	}
	return st.FormatSummary(sum), nil
}

func toolListCompetitions(st *store.Store, args map[string]any) (string, *toolError) {
	return store.FormatCompetitions(st.ListCompetitions(), st.FileStats), nil
}

func toolGetRelationships(st *store.Store, args map[string]any) (string, *toolError) {
	entity, terr := reqString(args, "entity", "get_relationships")
	if terr != nil {
		return "", terr
	}
	node, err := st.ResolveEntity(entity)
	if err != nil {
		return "", errf("%v", err)
	}
	g := st.Graph()
	var b strings.Builder
	switch node.Type {
	case store.NodeTeam:
		canon := strings.TrimPrefix(node.ID, "team:")
		fmt.Fprintf(&b, "Team: %s (%s matches in dataset)\n", node.Label, node.Props["matches"])
		b.WriteString("\nCompetitions (PLAYS_IN):\n")
		edges, _ := g.Neighbors(node.ID)
		comps := make([]storeRelEdge, 0)
		for _, e := range edges {
			if e.Relation == store.RelPlaysIn {
				comps = append(comps, storeRelEdge{to: e.To, weight: e.Weight})
			}
		}
		sort.Slice(comps, func(i, j int) bool { return comps[i].weight > comps[j].weight })
		for _, c := range comps {
			if n, ok := g.Node(c.to); ok {
				fmt.Fprintf(&b, "- %s: %d matches (seasons %s)\n", n.Label, c.weight, n.Props["seasons"])
			}
		}
		b.WriteString("\nMost frequent opponents (FACED):\n")
		for _, o := range st.TopOpponents(canon, 8) {
			fmt.Fprintf(&b, "- %s: %d meetings\n", o.Team, o.Matches)
		}
		b.WriteString("\nPlayers at this club (PLAYS_FOR, from FIFA data):\n")
		players := st.PlayersAtClub(canon)
		if len(players) == 0 {
			b.WriteString("- none (club not in the FIFA 19 player dataset)\n")
		} else {
			sort.Slice(players, func(i, j int) bool { return players[i].Overall > players[j].Overall })
			fmt.Fprintf(&b, "- %d player(s); top rated:\n", len(players))
			for i, p := range players {
				if i >= 5 {
					break
				}
				fmt.Fprintf(&b, "  %d. %s — overall %d, %s\n", i+1, p.Name, p.Overall, p.Position)
			}
		}
	case store.NodePlayer:
		fmt.Fprintf(&b, "Player: %s (FIFA ID %s)\n", node.Label, strings.TrimPrefix(node.ID, "player:"))
		p := node.Props
		fmt.Fprintf(&b, "- Nationality: %s | Age: %s | Overall: %s | Potential: %s | Position: %s | Club: %s\n",
			p["nationality"], p["age"], p["overall"], p["potential"], p["position"], p["club"])
		// Club node and teammates.
		edges, _ := g.Neighbors(node.ID)
		for _, e := range edges {
			if e.Relation != store.RelPlaysFor {
				continue
			}
			clubID := e.To
			if e.From == node.ID {
				clubID = e.To
			}
			clubNode, ok := g.Node(clubID)
			if !ok {
				continue
			}
			fmt.Fprintf(&b, "\nPlays for: %s\n", clubNode.Label)
			// Teammates: other players with PLAYS_FOR into the same club.
			type tmate struct {
				name    string
				overall int
			}
			var mates []tmate
			for _, ce := range g.InEdges(clubID) {
				if ce.Relation != store.RelPlaysFor || ce.From == node.ID {
					continue
				}
				if pn, ok := g.Node(ce.From); ok {
					ov := 0
					fmt.Sscanf(pn.Props["overall"], "%d", &ov)
					mates = append(mates, tmate{name: pn.Label, overall: ov})
				}
			}
			if len(mates) > 0 {
				sort.Slice(mates, func(i, j int) bool {
					if mates[i].overall != mates[j].overall {
						return mates[i].overall > mates[j].overall
					}
					return mates[i].name < mates[j].name
				})
				fmt.Fprintf(&b, "Top-rated teammates (%d total):\n", len(mates))
				for i, m := range mates {
					if i >= 5 {
						break
					}
					fmt.Fprintf(&b, "  %d. %s — overall %d\n", i+1, m.name, m.overall)
				}
			}
		}
	default:
		fmt.Fprintf(&b, "%s: %s (%s)\n", node.Type, node.Label, node.ID)
		for k, v := range node.Props {
			fmt.Fprintf(&b, "- %s: %s\n", k, v)
		}
	}
	return b.String(), nil
}

type storeRelEdge struct {
	to     string
	weight int
}

func toolGetDerbies(st *store.Store, args map[string]any) (string, *toolError) {
	season, terr := optionalInt(args, "season")
	if terr != nil {
		return "", terr
	}
	limit, terr := optionalInt(args, "limit")
	if terr != nil {
		return "", terr
	}
	if limit <= 0 {
		limit = 30
	}
	matches, err := st.DerbyMatches(season, argString(args, "competition"), limit)
	if err != nil {
		return "", errf("%v", err)
	}
	// Total for the truncation note: recompute without limit.
	totalMatches, err := st.DerbyMatches(season, argString(args, "competition"), 0)
	if err != nil {
		return "", errf("%v", err)
	}
	return st.FormatDerbies(matches, len(totalMatches)), nil
}
