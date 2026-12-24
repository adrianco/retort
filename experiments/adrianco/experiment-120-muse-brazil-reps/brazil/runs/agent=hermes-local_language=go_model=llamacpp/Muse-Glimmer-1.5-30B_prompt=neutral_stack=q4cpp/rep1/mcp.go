package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"
	"time"
)

// MCP JSON-RPC 2.0 over stdio (newline-delimited), stdlib only.
// Implements initialize, notifications/initialized, ping, tools/list, tools/call.

type rpcRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params"`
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

func writeJSON(w io.Writer, v any) {
	b, _ := json.Marshal(v)
	fmt.Fprintln(w, string(b))
}

func getStr(args map[string]any, key string) string {
	if v, ok := args[key].(string); ok {
		return v
	}
	return ""
}
func getInt(args map[string]any, key string, def int) int {
	switch v := args[key].(type) {
	case float64:
		return int(v)
	case string:
		var n int
		fmt.Sscanf(v, "%d", &n)
		return n
	case nil:
		return def
	}
	return def
}
func getBool(args map[string]any, key string) bool {
	if v, ok := args[key].(bool); ok {
		return v
	}
	return false
}

func toolResult(text string, structured any) map[string]any {
	res := map[string]any{
		"content": []map[string]any{{"type": "text", "text": text}},
		"isError": false,
	}
	if structured != nil {
		res["structuredContent"] = structured
	}
	return res
}

func jsonText(v any) string {
	b, _ := json.MarshalIndent(v, "", "  ")
	return string(b)
}

func (s *Store) callTool(name string, args map[string]any) (map[string]any, error) {
	switch name {
	case "search_matches":
		from, _ := time.Parse("2006-01-02", getStr(args, "date_from"))
		to, _ := time.Parse("2006-01-02", getStr(args, "date_to"))
		ms := s.SearchMatches(MatchQuery{Team: getStr(args, "team"), Opponent: getStr(args, "opponent"),
			Competition: getStr(args, "competition"), Season: getInt(args, "season", 0),
			From: from, To: to, Limit: getInt(args, "limit", 20)})
		return toolResult(jsonText(ms), ms), nil
	case "head_to_head":
		h := s.HeadToHead(getStr(args, "team_a"), getStr(args, "team_b"), getStr(args, "competition"), getInt(args, "season", 0))
		return toolResult(jsonText(h), h), nil
	case "team_stats":
		r := s.TeamStats(getStr(args, "team"), getStr(args, "competition"), getInt(args, "season", 0), getBool(args, "home_only"), getBool(args, "away_only"))
		return toolResult(jsonText(r), r), nil
	case "standings":
		rows := s.Standings(getStr(args, "competition"), getInt(args, "season", 0))
		return toolResult(jsonText(rows), rows), nil
	case "search_players":
		ps := s.SearchPlayers(PlayerQuery{Name: getStr(args, "name"), Nationality: getStr(args, "nationality"),
			Club: getStr(args, "club"), Position: getStr(args, "position"),
			MinOverall: getInt(args, "min_overall", 0), Limit: getInt(args, "limit", 20)})
		return toolResult(jsonText(ps), ps), nil
	case "competition_stats":
		st := s.CompetitionStats(getStr(args, "competition"), getInt(args, "season", 0))
		return toolResult(jsonText(st), st), nil
	case "biggest_wins":
		ms := s.BiggestWins(getStr(args, "competition"), getInt(args, "season", 0), getInt(args, "limit", 10))
		return toolResult(jsonText(ms), ms), nil
	case "best_records":
		recs := s.BestRecords(getBool(args, "home"), getStr(args, "competition"), getInt(args, "season", 0), getInt(args, "limit", 10))
		return toolResult(jsonText(recs), recs), nil
	case "list_competitions":
		cs := s.ListCompetitions()
		return toolResult(jsonText(cs), cs), nil
	case "list_teams":
		ts := s.ListTeams()
		return toolResult(jsonText(ts), ts), nil
	case "ask":
		q := getStr(args, "question")
		if q == "" {
			return nil, fmt.Errorf("ask requires a question")
		}
		return toolResult(s.Ask(q), nil), nil
	case "server_info":
		return toolResult(jsonText(map[string]any{"matches": len(s.Matches), "players": len(s.Players), "counts_by_file": s.Counts}), nil), nil
	}
	return nil, fmt.Errorf("unknown tool %q", name)
}

func toolDefs() []map[string]any {
	str := func(desc string) map[string]any { return map[string]any{"type": "string", "description": desc} }
	intp := func(desc string) map[string]any { return map[string]any{"type": "integer", "description": desc} }
	boolp := func(desc string) map[string]any { return map[string]any{"type": "boolean", "description": desc} }
	obj := func(props map[string]any, req ...string) map[string]any {
		m := map[string]any{"type": "object", "properties": props}
		if len(req) > 0 {
			m["required"] = req
		}
		return m
	}
	return []map[string]any{
		{"name": "search_matches", "description": "Search matches by team, opponent, competition, season, and/or date range.", "inputSchema": obj(map[string]any{"team": str("Team name, e.g. Flamengo"), "opponent": str("Opponent team name"), "competition": str("Brasileirao, Copa do Brasil, Copa Libertadores, Serie B, Serie C"), "season": intp("Season year"), "date_from": str("YYYY-MM-DD"), "date_to": str("YYYY-MM-DD"), "limit": intp("Max results (default 20)")})},
		{"name": "head_to_head", "description": "Head-to-head record and matches between two teams.", "inputSchema": obj(map[string]any{"team_a": str("First team"), "team_b": str("Second team"), "competition": str("Optional competition filter"), "season": intp("Optional season")}, "team_a", "team_b")},
		{"name": "team_stats", "description": "Wins/draws/losses and goals for a team, optionally home-only or away-only.", "inputSchema": obj(map[string]any{"team": str("Team name"), "competition": str("Optional competition"), "season": intp("Optional season"), "home_only": boolp("Home matches only"), "away_only": boolp("Away matches only")}, "team")},
		{"name": "standings", "description": "League standings calculated from match results for a competition and season.", "inputSchema": obj(map[string]any{"competition": str("Competition, default Brasileirao"), "season": intp("Season year")})},
		{"name": "search_players", "description": "Search FIFA player data by name, nationality, club, position, and minimum overall.", "inputSchema": obj(map[string]any{"name": str("Name substring"), "nationality": str("e.g. Brazil"), "club": str("Club substring"), "position": str("Position code (ST, GK) or group (forward, defender, midfielder)"), "min_overall": intp("Minimum overall rating"), "limit": intp("Max results (default 20)")})},
		{"name": "competition_stats", "description": "Aggregate goals, averages, and home/draw/away rates for a competition and season.", "inputSchema": obj(map[string]any{"competition": str("Competition"), "season": intp("Optional season")})},
		{"name": "biggest_wins", "description": "Largest victories by goal margin.", "inputSchema": obj(map[string]any{"competition": str("Optional competition"), "season": intp("Optional season"), "limit": intp("Max results (default 10)")})},
		{"name": "best_records", "description": "Teams ranked by home or away win rate (minimum 5 matches).", "inputSchema": obj(map[string]any{"home": boolp("Rank home records (default true)"), "competition": str("Optional competition"), "season": intp("Optional season"), "limit": intp("Max results (default 10)")})},
		{"name": "list_competitions", "description": "List all competitions present in the loaded data.", "inputSchema": obj(map[string]any{})},
		{"name": "list_teams", "description": "List all canonical team names present in the loaded data.", "inputSchema": obj(map[string]any{})},
		{"name": "ask", "description": "Answer a natural-language question about Brazilian soccer (matches, teams, players, standings, statistics).", "inputSchema": obj(map[string]any{"question": str("Natural-language question")}, "question")},
		{"name": "server_info", "description": "Report loaded match/player counts and per-file parse counts.", "inputSchema": obj(map[string]any{})},
	}
}

// handleRequest processes one JSON-RPC request; returns nil for notifications.
func (s *Store) handleRequest(req rpcRequest) *rpcResponse {
	if req.ID == nil || string(req.ID) == "null" {
		return nil // notification: no response
	}
	resp := &rpcResponse{JSONRPC: "2.0", ID: req.ID}
	fail := func(code int, msg string) *rpcResponse { resp.Error = &rpcError{Code: code, Message: msg}; return resp }
	switch req.Method {
	case "initialize":
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		_ = json.Unmarshal(req.Params, &p)
		ver := p.ProtocolVersion
		if ver == "" {
			ver = "2024-11-05"
		}
		resp.Result = map[string]any{
			"protocolVersion": ver,
			"capabilities":    map[string]any{"tools": map[string]any{}},
			"serverInfo":      map[string]any{"name": "brazilian-soccer-mcp", "version": "1.0.0"},
		}
	case "ping":
		resp.Result = map[string]any{}
	case "tools/list":
		resp.Result = map[string]any{"tools": toolDefs()}
	case "tools/call":
		var p struct {
			Name      string         `json:"name"`
			Arguments map[string]any `json:"arguments"`
		}
		if err := json.Unmarshal(req.Params, &p); err != nil || p.Name == "" {
			return fail(-32602, "invalid tools/call params")
		}
		if p.Arguments == nil {
			p.Arguments = map[string]any{}
		}
		res, err := s.callTool(p.Name, p.Arguments)
		if err != nil {
			return fail(-32602, err.Error())
		}
		resp.Result = res
	default:
		return fail(-32601, "method not found: "+req.Method)
	}
	return resp
}

func serveStdio(s *Store, in io.Reader, out io.Writer) {
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 1024*1024), 16*1024*1024)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		var req rpcRequest
		if err := json.Unmarshal([]byte(line), &req); err != nil {
			writeJSON(out, rpcResponse{JSONRPC: "2.0", Error: &rpcError{Code: -32700, Message: "parse error: " + err.Error()}})
			continue
		}
		if resp := s.handleRequest(req); resp != nil {
			writeJSON(out, resp)
		}
	}
}

func main() {
	dataDir := "data/kaggle"
	for i := 1; i < len(os.Args); i++ {
		if os.Args[i] == "-data" && i+1 < len(os.Args) {
			dataDir = os.Args[i+1]
			i++
		}
	}
	store, err := LoadStore(dataDir)
	if err != nil {
		fmt.Fprintln(os.Stderr, "load data:", err)
		os.Exit(1)
	}
	serveStdio(store, os.Stdin, os.Stdout)
}
