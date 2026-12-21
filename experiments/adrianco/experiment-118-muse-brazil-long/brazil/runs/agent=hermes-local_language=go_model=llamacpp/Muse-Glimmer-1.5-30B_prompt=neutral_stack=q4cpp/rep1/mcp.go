package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"sort"
	"strconv"
	"strings"
)

type RPCRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      interface{}     `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params,omitempty"`
}

type RPCResponse struct {
	JSONRPC string      `json:"jsonrpc"`
	ID      interface{} `json:"id,omitempty"`
	Result  interface{} `json:"result,omitempty"`
	Error   *RPCError   `json:"error,omitempty"`
}

type RPCError struct {
	Code    int         `json:"code"`
	Message string      `json:"message"`
	Data    interface{} `json:"data,omitempty"`
}

func rpcResult(id interface{}, result interface{}) RPCResponse {
	return RPCResponse{JSONRPC: "2.0", ID: id, Result: result}
}
func rpcError(id interface{}, code int, msg string) RPCResponse {
	return RPCResponse{JSONRPC: "2.0", ID: id, Error: &RPCError{Code: code, Message: msg}}
}

type toolDef struct {
	Name        string                 `json:"name"`
	Description string                 `json:"description"`
	InputSchema map[string]interface{} `json:"inputSchema"`
}

func strArg(args map[string]interface{}, key string) string {
	if v, ok := args[key].(string); ok {
		return v
	}
	return ""
}
func intArg(args map[string]interface{}, key string, def int) int {
	switch v := args[key].(type) {
	case float64:
		return int(v)
	case json.Number:
		if n, err := v.Int64(); err == nil {
			return int(n)
		}
	case string:
		if n, err := strconv.Atoi(v); err == nil {
			return n
		}
	}
	return def
}
func boolArg(args map[string]interface{}, key string) bool {
	if v, ok := args[key].(bool); ok {
		return v
	}
	return false
}

func schema(props map[string]interface{}, required ...string) map[string]interface{} {
	s := map[string]interface{}{"type": "object", "properties": props}
	if len(required) > 0 {
		s["required"] = required
	}
	return s
}
func strProp(desc string) map[string]interface{} {
	return map[string]interface{}{"type": "string", "description": desc}
}
func intProp(desc string) map[string]interface{} {
	return map[string]interface{}{"type": "integer", "description": desc}
}
func boolProp(desc string) map[string]interface{} {
	return map[string]interface{}{"type": "boolean", "description": desc}
}

func (s *Store) toolDefs() []toolDef {
	return []toolDef{
		{"search_matches", "Search matches by team, opponent, competition, season and/or date range. Returns matches sorted by date.", schema(map[string]interface{}{
			"team": strProp("Team name (home or away), e.g. Flamengo"), "opponent": strProp("Second team for head-to-head"),
			"competition": strProp("e.g. Brasileirão, Copa do Brasil, Copa Libertadores, Serie A"),
			"season":      intProp("Season year"), "date_from": strProp("YYYY-MM-DD"), "date_to": strProp("YYYY-MM-DD"),
			"limit": intProp("Max results"), "offset": intProp("Skip first N results"),
		})},
		{"head_to_head", "Head-to-head record and matches between two teams.", schema(map[string]interface{}{
			"team1": strProp("First team"), "team2": strProp("Second team"),
			"competition": strProp("Optional competition filter"), "season": intProp("Optional season"), "limit": intProp("Max matches returned (most recent)"),
		}, "team1", "team2")},
		{"team_stats", "Wins/draws/losses, goals and points for a team, with home/away splits.", schema(map[string]interface{}{
			"team": strProp("Team name"), "season": intProp("Optional season"), "competition": strProp("Optional competition"),
			"home_only": boolProp("Only home matches"), "away_only": boolProp("Only away matches"),
		}, "team")},
		{"standings", "League standings calculated from match results for a competition and season.", schema(map[string]interface{}{
			"competition": strProp("e.g. Brasileirão, Serie A"), "season": intProp("Season year"),
		})},
		{"search_players", "Search FIFA player data by name, nationality, club, position and/or minimum overall.", schema(map[string]interface{}{
			"name": strProp("Name substring"), "nationality": strProp("e.g. Brazil"), "club": strProp("Club substring"),
			"position": strProp("e.g. ST, GK, LW"), "min_overall": intProp("Minimum Overall rating"),
			"limit": intProp("Max results"), "offset": intProp("Skip first N"), "sort": strProp("overall (default), potential, name"),
		})},
		{"top_players", "Highest-rated players, optionally filtered by nationality, club or position.", schema(map[string]interface{}{
			"nationality": strProp("e.g. Brazil"), "club": strProp("Club substring"), "position": strProp("e.g. ST"),
			"limit": intProp("Max results (default 10)"),
		})},
		{"dataset_stats", "Aggregate statistics: matches, average goals, home/draw/away win rates, top-scoring team.", schema(map[string]interface{}{
			"competition": strProp("Optional competition"), "season": intProp("Optional season"),
		})},
		{"biggest_wins", "Matches with the largest goal margins.", schema(map[string]interface{}{
			"competition": strProp("Optional competition"), "season": intProp("Optional season"), "limit": intProp("Max results (default 10)"),
		})},
		{"team_competitions", "Competitions a team has played in, with match counts.", schema(map[string]interface{}{
			"team": strProp("Team name"),
		}, "team")},
		{"list_competitions", "List competitions present in the loaded data.", schema(map[string]interface{}{})},
		{"dataset_info", "Counts of matches and players per source file.", schema(map[string]interface{}{})},
		{"ask", "Answer a natural-language question about Brazilian soccer (matches, teams, players, standings, statistics).", schema(map[string]interface{}{
			"question": strProp("The question to answer"),
		}, "question")},
	}
}

func toolResult(text string, structured interface{}) map[string]interface{} {
	res := map[string]interface{}{
		"content": []map[string]interface{}{{"type": "text", "text": text}},
		"isError": false,
	}
	if structured != nil {
		res["structuredContent"] = structured
	}
	return res
}

func (s *Store) callTool(name string, args map[string]interface{}) (interface{}, error) {
	switch name {
	case "search_matches":
		ms := s.SearchMatches(MatchFilter{Team: strArg(args, "team"), Opponent: strArg(args, "opponent"), Competition: strArg(args, "competition"), Season: intArg(args, "season", 0), DateFrom: strArg(args, "date_from"), DateTo: strArg(args, "date_to"), Limit: intArg(args, "limit", 20), Offset: intArg(args, "offset", 0)})
		return toolResult(formatMatches(ms), ms), nil
	case "head_to_head":
		h := s.HeadToHead(strArg(args, "team1"), strArg(args, "team2"), strArg(args, "competition"), intArg(args, "season", 0), intArg(args, "limit", 20))
		return toolResult(fmt.Sprintf("%s vs %s: %s %d wins, %s %d wins, %d draws (%d total)\n\n%s", h.Team1, h.Team2, h.Team1, h.Team1Wins, h.Team2, h.Team2Wins, h.Draws, h.Total, formatMatches(h.Matches)), h), nil
	case "team_stats":
		st := s.TeamStats(strArg(args, "team"), intArg(args, "season", 0), strArg(args, "competition"), boolArg(args, "home_only"), boolArg(args, "away_only"))
		return toolResult(formatTeamStats(st), st), nil
	case "standings":
		rows := s.Standings(strArg(args, "competition"), intArg(args, "season", 0))
		return toolResult(formatStandings(rows, strArg(args, "competition"), intArg(args, "season", 0)), rows), nil
	case "search_players":
		ps := s.SearchPlayers(PlayerFilter{Name: strArg(args, "name"), Nationality: strArg(args, "nationality"), Club: strArg(args, "club"), Position: strArg(args, "position"), MinOverall: intArg(args, "min_overall", 0), Limit: intArg(args, "limit", 20), Offset: intArg(args, "offset", 0), Sort: strArg(args, "sort")})
		return toolResult(formatPlayers(ps), ps), nil
	case "top_players":
		f := PlayerFilter{Nationality: strArg(args, "nationality"), Club: strArg(args, "club"), Position: strArg(args, "position"), Limit: intArg(args, "limit", 10)}
		if f.Limit <= 0 {
			f.Limit = 10
		}
		ps := s.SearchPlayers(f)
		return toolResult(formatPlayers(ps), ps), nil
	case "dataset_stats":
		d := s.DatasetStats(strArg(args, "competition"), intArg(args, "season", 0))
		return toolResult(formatDatasetStats(d), d), nil
	case "biggest_wins":
		lim := intArg(args, "limit", 10)
		if lim <= 0 {
			lim = 10
		}
		ms := s.BiggestWins(strArg(args, "competition"), intArg(args, "season", 0), lim)
		return toolResult(formatMatches(ms), ms), nil
	case "team_competitions":
		comps := s.TeamCompetitions(strArg(args, "team"))
		var parts []string
		for k, v := range comps {
			parts = append(parts, fmt.Sprintf("%s: %d", k, v))
		}
		sort.Strings(parts)
		return toolResult(fmt.Sprintf("%s: %s", strArg(args, "team"), strings.Join(parts, "; ")), comps), nil
	case "list_competitions":
		set := map[string]bool{}
		for _, m := range s.Matches {
			set[m.Competition] = true
		}
		var comps []string
		for c := range set {
			comps = append(comps, c)
		}
		sort.Strings(comps)
		return toolResult(strings.Join(comps, "\n"), comps), nil
	case "dataset_info":
		info := map[string]interface{}{"matches": len(s.Matches), "players": len(s.Players), "files": s.FileCounts}
		var b strings.Builder
		fmt.Fprintf(&b, "Matches: %d\nPlayers: %d\nFiles:\n", len(s.Matches), len(s.Players))
		for _, k := range sortedKeys(s.FileCounts) {
			fmt.Fprintf(&b, "- %s: %d\n", k, s.FileCounts[k])
		}
		return toolResult(strings.TrimRight(b.String(), "\n"), info), nil
	case "ask":
		return toolResult(s.Ask(strArg(args, "question")), nil), nil
	}
	return nil, fmt.Errorf("unknown tool: %s", name)
}

func sortedKeys(m map[string]int) []string {
	ks := make([]string, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Strings(ks)
	return ks
}

func (s *Store) handle(req RPCRequest) *RPCResponse {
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
		return ptr(rpcResult(req.ID, map[string]interface{}{
			"protocolVersion": ver,
			"capabilities":    map[string]interface{}{"tools": map[string]interface{}{}},
			"serverInfo":      map[string]interface{}{"name": "brazilian-soccer-mcp", "version": "1.0.0"},
		}))
	case "notifications/initialized", "notifications/cancelled":
		return nil // notification: no response
	case "ping":
		return ptr(rpcResult(req.ID, map[string]interface{}{}))
	case "tools/list":
		return ptr(rpcResult(req.ID, map[string]interface{}{"tools": s.toolDefs()}))
	case "tools/call":
		var p struct {
			Name      string                 `json:"name"`
			Arguments map[string]interface{} `json:"arguments"`
		}
		if err := json.Unmarshal(req.Params, &p); err != nil {
			return ptr(rpcError(req.ID, -32602, "invalid params"))
		}
		res, err := s.callTool(p.Name, p.Arguments)
		if err != nil {
			return ptr(rpcError(req.ID, -32602, err.Error()))
		}
		return ptr(rpcResult(req.ID, res))
	}
	if strings.HasPrefix(req.Method, "notifications/") {
		return nil
	}
	return ptr(rpcError(req.ID, -32601, "method not found: "+req.Method))
}

func ptr(r RPCResponse) *RPCResponse { return &r }

func ServeStdio(in io.Reader, out io.Writer, store *Store) {
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 1024*1024), 16*1024*1024)
	enc := json.NewEncoder(out)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		var req RPCRequest
		if err := json.Unmarshal([]byte(line), &req); err != nil {
			_ = enc.Encode(rpcError(nil, -32700, "parse error"))
			continue
		}
		if resp := store.handle(req); resp != nil {
			_ = enc.Encode(resp)
		}
	}
}

func main() {
	dataDir := "data/kaggle"
	if v := os.Getenv("DATA_DIR"); v != "" {
		dataDir = v
	}
	for _, a := range os.Args[1:] {
		if strings.HasPrefix(a, "-data=") {
			dataDir = strings.TrimPrefix(a, "-data=")
		} else if a == "-data" && false {
			// handled below
		}
	}
	// Support "-data <dir>" form too.
	for i, a := range os.Args[1:] {
		if a == "-data" && i+2 < len(os.Args) {
			dataDir = os.Args[i+2]
		}
	}
	store, err := LoadStore(dataDir)
	if err != nil {
		fmt.Fprintln(os.Stderr, "failed to load data:", err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "brazilian-soccer-mcp: loaded %d matches, %d players from %s\n", len(store.Matches), len(store.Players), dataDir)
	ServeStdio(os.Stdin, os.Stdout, store)
}
