package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"sort"
	"strings"
)

// MCPServer implements the Model Context Protocol over newline-delimited
// JSON-RPC 2.0 on stdio (the standard transport for local MCP servers).
// Handle is transport-independent so it is unit-testable without a pipe.
type MCPServer struct {
	store   *Store
	version string
}

type rpcRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params,omitempty"`
}

type rpcResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Result  any             `json:"result,omitempty"`
	Error   *rpcError       `json:"error,omitempty"`
}

type rpcError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

// Handle processes one JSON-RPC message. shouldRespond is false for
// notifications (no id), which must receive no reply per the spec.
func (s *MCPServer) Handle(raw []byte) ([]byte, bool) {
	var req rpcRequest
	if err := json.Unmarshal(raw, &req); err != nil {
		return marshal(rpcResponse{JSONRPC: "2.0", Error: &rpcError{Code: -32700, Message: "parse error: " + err.Error()}}), true
	}
	if req.ID == nil {
		// Notification: acknowledge nothing (notifications/initialized etc.).
		return nil, false
	}
	resp := rpcResponse{JSONRPC: "2.0", ID: req.ID}
	result, err := s.dispatch(req.Method, req.Params)
	if err != nil {
		code := -32601
		if err.Error() == "method not supported" {
			code = -32601
		} else {
			code = -32602
		}
		resp.Error = &rpcError{Code: code, Message: err.Error()}
	} else {
		resp.Result = result
	}
	return marshal(resp), true
}

func marshal(v any) []byte {
	b, err := json.Marshal(v)
	if err != nil {
		return []byte(`{"jsonrpc":"2.0","error":{"code":-32603,"message":"internal error"}}`)
	}
	return b
}

func (s *MCPServer) dispatch(method string, params json.RawMessage) (any, error) {
	switch method {
	case "initialize":
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		_ = json.Unmarshal(params, &p)
		ver := p.ProtocolVersion
		if ver == "" {
			ver = "2024-11-05"
		}
		return map[string]any{
			"protocolVersion": ver,
			"capabilities":    map[string]any{"tools": map[string]any{}, "resources": map[string]any{}, "prompts": map[string]any{}},
			"serverInfo":      map[string]any{"name": "brazilian-soccer-mcp", "version": s.version},
		}, nil
	case "ping":
		return map[string]any{}, nil
	case "tools/list":
		return map[string]any{"tools": toolDefs()}, nil
	case "tools/call":
		var p struct {
			Name      string         `json:"name"`
			Arguments map[string]any `json:"arguments"`
		}
		if err := json.Unmarshal(params, &p); err != nil {
			return nil, fmt.Errorf("invalid tools/call params: %w", err)
		}
		text, err := s.callTool(p.Name, p.Arguments)
		if err != nil {
			// Tool-level errors are returned as isError results, not protocol errors.
			return map[string]any{"content": []any{textContent("Error: " + err.Error())}, "isError": true}, nil
		}
		return map[string]any{"content": []any{textContent(text)}}, nil
	case "resources/list":
		return map[string]any{"resources": []any{
			map[string]any{"uri": "data://summary", "name": "Dataset summary", "mimeType": "application/json", "description": "Counts and coverage of all loaded datasets."},
			map[string]any{"uri": "data://competitions", "name": "Competitions", "mimeType": "text/plain", "description": "Competitions and seasons present in the data."},
		}}, nil
	case "resources/read":
		var p struct {
			URI string `json:"uri"`
		}
		if err := json.Unmarshal(params, &p); err != nil {
			return nil, fmt.Errorf("invalid resources/read params: %w", err)
		}
		switch p.URI {
		case "data://summary":
			b, _ := json.MarshalIndent(s.store.Summary(), "", "  ")
			return map[string]any{"contents": []any{map[string]any{"uri": p.URI, "mimeType": "application/json", "text": string(b)}}}, nil
		case "data://competitions":
			seen := map[string]bool{}
			for _, m := range s.store.Matches {
				seen[m.Competition+" ("+itoa(m.Season)+")"] = true
			}
			keys := make([]string, 0, len(seen))
			for k := range seen {
				keys = append(keys, k)
			}
			sort.Strings(keys)
			return map[string]any{"contents": []any{map[string]any{"uri": p.URI, "mimeType": "text/plain", "text": strings.Join(keys, "\n")}}}, nil
		default:
			return nil, fmt.Errorf("unknown resource: %s", p.URI)
		}
	case "prompts/list":
		return map[string]any{"prompts": []any{map[string]any{
			"name": "ask_about_brazilian_soccer", "description": "Ask a natural-language question about Brazilian soccer data.",
			"arguments": []any{map[string]any{"name": "question", "description": "The question to answer.", "required": true}},
		}}}, nil
	case "prompts/get":
		var p struct {
			Name string `json:"name"`
		}
		_ = json.Unmarshal(params, &p)
		if p.Name != "ask_about_brazilian_soccer" {
			return nil, fmt.Errorf("unknown prompt: %s", p.Name)
		}
		return map[string]any{"description": "Answer a Brazilian soccer question with the ask tool.", "messages": []any{
			map[string]any{"role": "user", "content": map[string]any{"type": "text", "text": "Use the ask tool to answer: {question}"}},
		}}, nil
	default:
		return nil, fmt.Errorf("method not supported")
	}
}

func textContent(t string) map[string]any {
	return map[string]any{"type": "text", "text": t}
}

func itoa(n int) string {
	if n == 0 {
		return "0"
	}
	neg := n < 0
	if neg {
		n = -n
	}
	var d []byte
	for n > 0 {
		d = append([]byte{byte('0' + n%10)}, d...)
		n /= 10
	}
	if neg {
		return "-" + string(d)
	}
	return string(d)
}

func stringSchema(description string) map[string]any {
	return map[string]any{"type": "string", "description": description}
}
func intSchema(description string) map[string]any {
	return map[string]any{"type": "integer", "description": description}
}

func toolDefs() []map[string]any {
	matchProps := map[string]any{
		"team":        stringSchema("Team name (home, away, or either), e.g. 'Flamengo' or 'Palmeiras-SP'"),
		"opponent":    stringSchema("Second team for head-to-head matches, used with team"),
		"home_team":   stringSchema("Home team only"),
		"away_team":   stringSchema("Away team only"),
		"competition": stringSchema("Brasileirão, Serie A/B/C, Copa do Brasil, or Copa Libertadores"),
		"season":      intSchema("Season year, e.g. 2019"),
		"from":        stringSchema("Earliest date (YYYY-MM-DD or DD/MM/YYYY)"),
		"to":          stringSchema("Latest date, inclusive"),
		"limit":       intSchema("Maximum matches to return (default 20)"),
	}
	return []map[string]any{
		{"name": "search_matches", "description": "Search matches by team, opponent, competition, season and date range.", "inputSchema": map[string]any{"type": "object", "properties": matchProps}},
		{"name": "head_to_head", "description": "Head-to-head record and matches between two teams.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"team_a": stringSchema("First team"), "team_b": stringSchema("Second team")}, "required": []any{"team_a", "team_b"}}},
		{"name": "team_statistics", "description": "Wins, losses, draws and goals for a team, optionally by season, competition and venue.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"team": stringSchema("Team name"), "season": intSchema("Season year"), "competition": stringSchema("Competition"), "home_only": map[string]any{"type": "boolean", "description": "Home matches only"}, "away_only": map[string]any{"type": "boolean", "description": "Away matches only"}}, "required": []any{"team"}}},
		{"name": "standings", "description": "League standings calculated from match results for a competition and season.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"competition": stringSchema("Competition"), "season": intSchema("Season year")}, "required": []any{"competition", "season"}}},
		{"name": "top_scoring_teams", "description": "Rank teams by goals scored in a competition and season.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"competition": stringSchema("Competition"), "season": intSchema("Season year"), "limit": intSchema("Max teams (default 10)")}}},
		{"name": "biggest_wins", "description": "Largest-margin victories in a competition.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"competition": stringSchema("Competition"), "limit": intSchema("Max results (default 10)")}}},
		{"name": "competition_statistics", "description": "Average goals per match and home/away/draw rates for a competition and season.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"competition": stringSchema("Competition"), "season": intSchema("Season year")}}},
		{"name": "best_record", "description": "Rank teams by win rate at home or away (minimum 5 matches by default).", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"competition": stringSchema("Competition"), "season": intSchema("Season year"), "venue": stringSchema("home or away (default home)"), "limit": intSchema("Max teams (default 10)")}}},
		{"name": "search_players", "description": "Search FIFA player data by name, nationality, club, position (or group: forward, midfielder, defender, goalkeeper) and minimum Overall.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"name": stringSchema("Name substring"), "nationality": stringSchema("e.g. Brazil"), "club": stringSchema("Club substring"), "position": stringSchema("Position code (ST, GK...) or group (forward, midfielder, defender, goalkeeper)"), "min_overall": intSchema("Minimum Overall rating"), "limit": intSchema("Max players (default 20)")}}},
		{"name": "brazilian_players_by_club", "description": "Count and average rating of Brazilian players per FIFA club.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"limit": intSchema("Max clubs (default 10)")}}},
		{"name": "derbies", "description": "Matches between traditional rival pairs, optionally filtered by season and competition.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"season": intSchema("Season year"), "competition": stringSchema("Competition")}}},
		{"name": "competitions_for_team", "description": "List the competitions a team appears in.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"team": stringSchema("Team name")}, "required": []any{"team"}}},
		{"name": "dataset_summary", "description": "Counts and coverage of all loaded datasets.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{}}},
		{"name": "ask", "description": "Answer a natural-language question about Brazilian soccer, e.g. 'What matches did Palmeiras play in 2023?', 'Who won the 2019 Brasileirão?', 'Top Brazilian players'.", "inputSchema": map[string]any{"type": "object", "properties": map[string]any{"question": stringSchema("Natural-language question")}, "required": []any{"question"}}},
	}
}

func (s *MCPServer) callTool(name string, args map[string]any) (string, error) {
	if args == nil {
		args = map[string]any{}
	}
	switch name {
	case "search_matches":
		limit, _ := intArg(args, "limit")
		return FormatMatches(s.store.SearchMatches(MatchQuery{
			Team: strArg(args, "team"), Opponent: strArg(args, "opponent"),
			HomeTeam: strArg(args, "home_team"), AwayTeam: strArg(args, "away_team"),
			Competition: strArg(args, "competition"), Season: mustInt(args, "season"),
			From: strArg(args, "from"), To: strArg(args, "to"), Limit: limit,
		}), ""), nil
	case "head_to_head":
		a, b := strArg(args, "team_a", "team", "team1"), strArg(args, "team_b", "opponent", "team2")
		if a == "" || b == "" {
			return "", fmt.Errorf("head_to_head requires team_a and team_b")
		}
		return FormatHeadToHead(s.store.HeadToHead(a, b)), nil
	case "team_statistics":
		team := strArg(args, "team")
		if team == "" {
			return "", fmt.Errorf("team_statistics requires team")
		}
		return FormatTeamStats(s.store.TeamStats(team, mustInt(args, "season"), strArg(args, "competition"), boolArg(args, "home_only"), boolArg(args, "away_only"))), nil
	case "standings":
		c, season := strArg(args, "competition"), mustInt(args, "season")
		if c == "" || season == 0 {
			return "", fmt.Errorf("standings requires competition and season")
		}
		return FormatStandings(s.store.Standings(c, season), c, season), nil
	case "top_scoring_teams":
		limit, _ := intArg(args, "limit")
		if limit == 0 {
			limit = 10
		}
		var b strings.Builder
		fmt.Fprintf(&b, "Top scoring teams (%s %d):\n", CanonicalCompetition(strArg(args, "competition")), mustInt(args, "season"))
		for i, t := range s.store.TopScoringTeams(strArg(args, "competition"), mustInt(args, "season"), limit) {
			fmt.Fprintf(&b, "%d. %s - %d goals in %d matches\n", i+1, t.Team, t.GoalsFor, t.Played)
		}
		return b.String(), nil
	case "biggest_wins":
		limit, _ := intArg(args, "limit")
		if limit == 0 {
			limit = 10
		}
		return FormatBiggestWins(s.store.BiggestWins(strArg(args, "competition"), limit), strArg(args, "competition")), nil
	case "competition_statistics":
		return FormatCompetitionStats(s.store.CompetitionStats(strArg(args, "competition"), mustInt(args, "season"))), nil
	case "best_record":
		limit, _ := intArg(args, "limit")
		if limit == 0 {
			limit = 10
		}
		away := strings.EqualFold(strArg(args, "venue"), "away")
		return FormatBestRecord(s.store.BestRecord(strArg(args, "competition"), mustInt(args, "season"), away, limit, 5), away), nil
	case "search_players":
		minO, _ := intArg(args, "min_overall", "minOverall")
		limit, _ := intArg(args, "limit")
		return FormatPlayers(s.store.SearchPlayers(PlayerQuery{
			Name: strArg(args, "name"), Nationality: strArg(args, "nationality"), Club: strArg(args, "club"),
			Position: strArg(args, "position"), MinOverall: minO, Limit: limit,
		}), ""), nil
	case "brazilian_players_by_club":
		limit, _ := intArg(args, "limit")
		if limit == 0 {
			limit = 10
		}
		var b strings.Builder
		b.WriteString("Brazilian players by club (FIFA data):\n")
		for _, e := range s.store.BrazilianPlayersByClub(limit) {
			fmt.Fprintf(&b, "- %s: %d players (avg rating: %.1f)\n", e["club"], e["count"], e["avg_overall"].(float64))
		}
		return b.String(), nil
	case "derbies":
		return FormatMatches(s.store.Derbies(mustInt(args, "season"), strArg(args, "competition")), "Derbies:"), nil
	case "competitions_for_team":
		team := strArg(args, "team")
		if team == "" {
			return "", fmt.Errorf("competitions_for_team requires team")
		}
		return fmt.Sprintf("%s has played in: %s", team, strings.Join(s.store.CompetitionsFor(team), ", ")), nil
	case "dataset_summary":
		b, _ := json.MarshalIndent(s.store.Summary(), "", "  ")
		return string(b), nil
	case "ask":
		q := strArg(args, "question", "query")
		if q == "" {
			return "", fmt.Errorf("ask requires question")
		}
		return s.store.AnswerQuestion(q), nil
	default:
		return "", fmt.Errorf("unknown tool: %s", name)
	}
}

func mustInt(args map[string]any, names ...string) int {
	n, _ := intArg(args, names...)
	return n
}
func boolArg(args map[string]any, names ...string) bool {
	for _, n := range names {
		if v, ok := args[n]; ok {
			if b, ok := v.(bool); ok {
				return b
			}
		}
	}
	return false
}

// Serve reads newline-delimited JSON-RPC requests from in and writes
// responses to out until EOF. Notifications get no reply.
func (s *MCPServer) Serve(in io.Reader, out io.Writer) {
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 64*1024), 10*1024*1024)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		if resp, ok := s.Handle([]byte(line)); ok {
			fmt.Fprintln(out, string(resp))
		}
	}
}
