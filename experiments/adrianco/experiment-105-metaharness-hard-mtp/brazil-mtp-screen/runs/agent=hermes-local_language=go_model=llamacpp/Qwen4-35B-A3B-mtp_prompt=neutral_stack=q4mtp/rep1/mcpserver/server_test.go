package mcpserver

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"strings"
	"sync"
	"testing"

	"brazilian-soccer-mcp/store"
)

var (
	testStoreOnce sync.Once
	testStore     *store.Store
	testStoreErr  error
)

func mustStore(t *testing.T) *store.Store {
	t.Helper()
	testStoreOnce.Do(func() {
		testStore, testStoreErr = store.Load("../data/kaggle")
	})
	if testStoreErr != nil {
		t.Fatalf("loading datasets: %v", testStoreErr)
	}
	return testStore
}

func newTestServer(t *testing.T) *Server {
	t.Helper()
	return New(mustStore(t))
}

// rpcResp is a decoded JSON-RPC 2.0 response.
type rpcResp struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  json.RawMessage `json:"result"`
	Error   *struct {
		Code    int    `json:"code"`
		Message string `json:"message"`
	} `json:"error"`
}

func call(t *testing.T, s *Server, method string, params any) rpcResp {
	t.Helper()
	req := map[string]any{"jsonrpc": "2.0", "id": 1, "method": method}
	if params != nil {
		req["params"] = params
	}
	payload, err := json.Marshal(req)
	if err != nil {
		t.Fatalf("marshal request: %v", err)
	}
	respBytes := s.HandleMessage(payload)
	if respBytes == nil {
		t.Fatalf("%s: no response", method)
	}
	var r rpcResp
	if err := json.Unmarshal(respBytes, &r); err != nil {
		t.Fatalf("%s: unmarshal response %q: %v", method, respBytes, err)
	}
	return r
}

func callTool(t *testing.T, s *Server, name string, args map[string]any) (map[string]any, bool) {
	t.Helper()
	r := call(t, s, "tools/call", map[string]any{"name": name, "arguments": args})
	if r.Error != nil {
		t.Fatalf("tools/call %s: rpc error %d %s", name, r.Error.Code, r.Error.Message)
	}
	var result struct {
		Content []struct {
			Type string `json:"type"`
			Text string `json:"text"`
		} `json:"content"`
		IsError bool `json:"isError"`
	}
	if err := json.Unmarshal(r.Result, &result); err != nil {
		t.Fatalf("tools/call %s: bad result envelope: %v", name, err)
	}
	if len(result.Content) == 0 || result.Content[0].Type != "text" {
		t.Fatalf("tools/call %s: expected one text content block", name)
	}
	var payload map[string]any
	if !result.IsError {
		if err := json.Unmarshal([]byte(result.Content[0].Text), &payload); err != nil {
			t.Fatalf("tools/call %s: content is not JSON: %v (%s)", name, err, truncate(result.Content[0].Text, 120))
		}
	}
	return payload, result.IsError
}

func truncate(s string, n int) string {
	if len(s) <= n {
		return s
	}
	return s[:n] + "..."
}

// Feature: MCP Protocol

func TestServer_Initialize(t *testing.T) {
	s := newTestServer(t)

	// Supported protocol version is echoed.
	r := call(t, s, "initialize", map[string]any{"protocolVersion": "2025-03-26", "capabilities": map[string]any{}, "clientInfo": map[string]any{"name": "test"}})
	if r.Error != nil {
		t.Fatalf("initialize: %d %s", r.Error.Code, r.Error.Message)
	}
	var result struct {
		ProtocolVersion string `json:"protocolVersion"`
		Capabilities    struct {
			Tools struct {
				ListChanged bool `json:"listChanged"`
			} `json:"tools"`
		} `json:"capabilities"`
		ServerInfo struct {
			Name    string `json:"name"`
			Version string `json:"version"`
		} `json:"serverInfo"`
		Instructions string `json:"instructions"`
	}
	if err := json.Unmarshal(r.Result, &result); err != nil {
		t.Fatalf("bad initialize result: %v", err)
	}
	if result.ProtocolVersion != "2025-03-26" {
		t.Errorf("protocolVersion = %q, want echo of 2025-03-26", result.ProtocolVersion)
	}
	if result.ServerInfo.Name != ServerName || result.ServerInfo.Version != ServerVersion {
		t.Errorf("serverInfo = %s %s, want %s %s", result.ServerInfo.Name, result.ServerInfo.Version, ServerName, ServerVersion)
	}
	if result.Instructions == "" {
		t.Errorf("expected non-empty instructions")
	}

	// Unknown protocol version falls back to the default.
	r = call(t, s, "initialize", map[string]any{"protocolVersion": "1999-01-01"})
	var fb struct {
		ProtocolVersion string `json:"protocolVersion"`
	}
	_ = json.Unmarshal(r.Result, &fb)
	if fb.ProtocolVersion != defaultProtocolVersion {
		t.Errorf("fallback protocolVersion = %q, want %q", fb.ProtocolVersion, defaultProtocolVersion)
	}

	// initialize without params still works.
	r = call(t, s, "initialize", nil)
	if r.Error != nil {
		t.Errorf("initialize without params: %d %s", r.Error.Code, r.Error.Message)
	}
}

func TestServer_PingAndEmptyLists(t *testing.T) {
	s := newTestServer(t)

	if r := call(t, s, "ping", nil); r.Error != nil {
		t.Errorf("ping: %d %s", r.Error.Code, r.Error.Message)
	}
	r := call(t, s, "resources/list", nil)
	if !strings.Contains(string(r.Result), "resources") {
		t.Errorf("resources/list = %s", r.Result)
	}
	r = call(t, s, "prompts/list", nil)
	if !strings.Contains(string(r.Result), "prompts") {
		t.Errorf("prompts/list = %s", r.Result)
	}
}

func TestServer_ToolsList(t *testing.T) {
	s := newTestServer(t)

	r := call(t, s, "tools/list", nil)
	if r.Error != nil {
		t.Fatalf("tools/list: %v", r.Error)
	}
	var result struct {
		Tools []struct {
			Name        string         `json:"name"`
			Description string         `json:"description"`
			InputSchema map[string]any `json:"inputSchema"`
		} `json:"tools"`
	}
	if err := json.Unmarshal(r.Result, &result); err != nil {
		t.Fatalf("bad tools/list result: %v", err)
	}

	want := map[string]bool{
		"list_datasets": false, "search_matches": false, "team_stats": false,
		"head_to_head": false, "standings": false, "compare_seasons": false,
		"dataset_statistics": false, "biggest_wins": false, "list_teams": false,
		"search_players": false, "club_players": false, "top_players": false,
		"team_overview": false,
	}
	for _, tool := range result.Tools {
		if _, ok := want[tool.Name]; !ok {
			t.Errorf("unexpected tool %q", tool.Name)
			continue
		}
		want[tool.Name] = true
		if tool.Description == "" {
			t.Errorf("tool %s has no description", tool.Name)
		}
		if tool.InputSchema["type"] != "object" {
			t.Errorf("tool %s inputSchema.type = %v, want object", tool.Name, tool.InputSchema["type"])
		}
	}
	for name, seen := range want {
		if !seen {
			t.Errorf("tool %s missing from tools/list", name)
		}
	}
	if len(result.Tools) != 13 {
		t.Errorf("tool count = %d, want 13", len(result.Tools))
	}
}

func TestServer_ToolsCallStandings(t *testing.T) {
	s := newTestServer(t)

	payload, isErr := callTool(t, s, "standings", map[string]any{
		"dataset": "brasileirao", "season": 2019,
	})
	if isErr {
		t.Fatalf("standings reported isError")
	}
	table, ok := payload["table"].([]any)
	if !ok || len(table) != 20 {
		t.Fatalf("table = %v, want 20 rows", payload["table"])
	}
	first, _ := table[0].(map[string]any)
	if first["key"] != "flamengo" || first["points"] != float64(90) {
		t.Errorf("champion = %v, want flamengo 90", first)
	}
}

func TestServer_ToolsCallErrors(t *testing.T) {
	s := newTestServer(t)

	// Missing required argument -> tool-level error (isError), not rpc error.
	_, isErr := callTool(t, s, "standings", map[string]any{})
	if !isErr {
		t.Errorf("standings without season should be isError")
	}
	_, isErr = callTool(t, s, "club_players", map[string]any{})
	if !isErr {
		t.Errorf("club_players without club should be isError")
	}
	_, isErr = callTool(t, s, "team_stats", map[string]any{})
	if !isErr {
		t.Errorf("team_stats without team should be isError")
	}
	_, isErr = callTool(t, s, "head_to_head", map[string]any{"team_a": "Flamengo"})
	if !isErr {
		t.Errorf("head_to_head without team_b should be isError")
	}
	_, isErr = callTool(t, s, "compare_seasons", map[string]any{})
	if !isErr {
		t.Errorf("compare_seasons without seasons should be isError")
	}
	_, isErr = callTool(t, s, "team_overview", map[string]any{})
	if !isErr {
		t.Errorf("team_overview without team should be isError")
	}

	// Unknown tool -> JSON-RPC error.
	r := call(t, s, "tools/call", map[string]any{"name": "no_such_tool"})
	if r.Error == nil || r.Error.Code != codeInvalidParams {
		t.Errorf("unknown tool: error = %+v, want code %d", r.Error, codeInvalidParams)
	}
	// Missing tool name -> JSON-RPC error.
	r = call(t, s, "tools/call", map[string]any{"arguments": map[string]any{}})
	if r.Error == nil || r.Error.Code != codeInvalidParams {
		t.Errorf("missing tool name: error = %+v", r.Error)
	}
}

func TestServer_ProtocolErrors(t *testing.T) {
	s := newTestServer(t)

	// Unknown method -> -32601.
	r := call(t, s, "no/such/method", nil)
	if r.Error == nil || r.Error.Code != codeMethodNotFound {
		t.Errorf("unknown method: %+v, want %d", r.Error, codeMethodNotFound)
	}

	// Malformed JSON -> -32700 with null id.
	resp := s.HandleMessage([]byte("{not json"))
	if resp == nil {
		t.Fatalf("malformed JSON produced no response")
	}
	var rr rpcResp
	if err := json.Unmarshal(resp, &rr); err != nil {
		t.Fatalf("bad parse-error response: %v", err)
	}
	if rr.Error == nil || rr.Error.Code != codeParseError {
		t.Errorf("parse error: %+v, want %d", rr.Error, codeParseError)
	}
	if string(rr.ID) != "null" {
		t.Errorf("parse error id = %s, want null", rr.ID)
	}

	// Notifications get no response.
	if resp := s.HandleMessage([]byte(`{"jsonrpc":"2.0","method":"notifications/initialized"}`)); resp != nil {
		t.Errorf("notification produced response: %s", resp)
	}
}

func TestServer_ArgumentCoercion(t *testing.T) {
	s := newTestServer(t)

	// Clients may send numbers as strings; both forms must agree.
	a, errA := callTool(t, s, "standings", map[string]any{"dataset": "brasileirao", "season": 2019})
	b, errB := callTool(t, s, "standings", map[string]any{"dataset": "brasileirao", "season": "2019"})
	if errA != errB {
		t.Fatalf("coercion changed isError: %v vs %v", errA, errB)
	}
	if len(a) != len(b) {
		t.Fatalf("coercion changed result shape")
	}
	ta, _ := json.Marshal(a["table"])
	tb, _ := json.Marshal(b["table"])
	if !bytes.Equal(ta, tb) {
		t.Errorf("string season produced a different table")
	}

	// search_matches with a string limit.
	payload, isErr := callTool(t, s, "search_matches", map[string]any{
		"team": "Palmeiras", "season": 2019, "dataset": "brasileirao", "limit": "5",
	})
	if isErr {
		t.Fatalf("search_matches with string limit errored")
	}
	matches, _ := payload["matches"].([]any)
	if len(matches) != 5 {
		t.Errorf("limit '5' returned %d matches, want 5", len(matches))
	}
}

func TestServer_EveryToolSmoke(t *testing.T) {
	s := newTestServer(t)

	cases := []struct {
		tool string
		args map[string]any
	}{
		{"list_datasets", map[string]any{}},
		{"search_matches", map[string]any{"team": "Flamengo", "limit": 3}},
		{"team_stats", map[string]any{"team": "Palmeiras", "season": 2019, "dataset": "brasileirao"}},
		{"head_to_head", map[string]any{"team_a": "Flamengo", "team_b": "Fluminense", "dataset": "brasileirao"}},
		{"standings", map[string]any{"dataset": "brasileirao", "season": 2019}},
		{"compare_seasons", map[string]any{"seasons": []any{2018, 2019}}},
		{"dataset_statistics", map[string]any{}},
		{"biggest_wins", map[string]any{"limit": 3}},
		{"list_teams", map[string]any{"dataset": "brasileirao"}},
		{"search_players", map[string]any{"name": "Neymar"}},
		{"club_players", map[string]any{"club": "Santos"}},
		{"top_players", map[string]any{"nationality": "Brazil", "limit": 3}},
		{"team_overview", map[string]any{"team": "Palmeiras", "season": 2019}},
	}
	if len(cases) != len(s.Tools()) {
		t.Errorf("smoke covers %d tools, server exposes %d", len(cases), len(s.Tools()))
	}
	for _, tc := range cases {
		t.Run(tc.tool, func(t *testing.T) {
			payload, isErr := callTool(t, s, tc.tool, tc.args)
			if isErr {
				t.Fatalf("%s errored: %v", tc.tool, payload)
			}
			// Round-trip: the payload must re-marshal cleanly.
			if _, err := json.Marshal(payload); err != nil {
				t.Errorf("%s payload not marshalable: %v", tc.tool, err)
			}
		})
	}
}

// Feature: stdio framing

func frame(payload []byte) string {
	return fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(payload), payload)
}

func TestServer_ServeFramedAndBare(t *testing.T) {
	s := newTestServer(t)

	in := &bytes.Buffer{}
	// Framed initialize.
	b, _ := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": 1, "method": "initialize",
		"params": map[string]any{"protocolVersion": "2024-11-05"}})
	in.WriteString(frame(b))
	// Bare (unframed) JSON line — lenient mode.
	in.WriteString(`{"jsonrpc":"2.0","id":2,"method":"ping"}` + "\n")
	// Notification: framed, no response expected.
	b, _ = json.Marshal(map[string]any{"jsonrpc": "2.0", "method": "notifications/initialized"})
	in.WriteString(frame(b))
	// Framed tools/call.
	b, _ = json.Marshal(map[string]any{"jsonrpc": "2.0", "id": 3, "method": "tools/call",
		"params": map[string]any{"name": "list_datasets", "arguments": map[string]any{}}})
	in.WriteString(frame(b))

	var out bytes.Buffer
	if err := s.Serve(io.MultiReader(in, strings.NewReader("")), &out); err != nil {
		t.Fatalf("Serve: %v", err)
	}

	// Parse the framed output stream.
	resp := readFrames(t, out.Bytes())
	if len(resp) != 3 {
		t.Fatalf("got %d framed responses, want 3 (notification must not reply)", len(resp))
	}
	ids := []string{}
	for _, r := range resp {
		ids = append(ids, string(r.ID))
		if r.Error != nil {
			t.Errorf("response %s: error %d %s", r.ID, r.Error.Code, r.Error.Message)
		}
	}
	if strings.Join(ids, ",") != "1,2,3" {
		t.Errorf("response ids = %v, want [1 2 3]", ids)
	}
	// The initialize response must carry the protocol version.
	if !strings.Contains(string(resp[0].Result), "2024-11-05") {
		t.Errorf("initialize result lacks protocol version: %s", resp[0].Result)
	}
	// The tools/call response must list the six datasets.
	if !strings.Contains(string(resp[2].Result), "list_datasets") &&
		!strings.Contains(string(resp[2].Result), "brasileirao") {
		t.Errorf("list_datasets result unexpected: %s", truncate(string(resp[2].Result), 200))
	}
}

func readFrames(t *testing.T, data []byte) []rpcResp {
	t.Helper()
	br := bufio.NewReader(bytes.NewReader(data))
	var out []rpcResp
	for {
		// Read header line.
		line, err := br.ReadString('\n')
		if err != nil && err != io.EOF {
			t.Fatalf("read header: %v", err)
		}
		line = strings.TrimRight(line, "\r\n")
		if line == "" {
			if err == io.EOF {
				return out
			}
			continue
		}
		if !strings.HasPrefix(line, "Content-Length:") {
			t.Fatalf("unexpected stream content %q", line)
		}
		var n int
		if _, err := fmt.Sscanf(line, "Content-Length: %d", &n); err != nil {
			t.Fatalf("bad Content-Length %q: %v", line, err)
		}
		// Consume remaining headers until blank line.
		for {
			h, herr := br.ReadString('\n')
			if herr != nil && herr != io.EOF {
				t.Fatalf("read header: %v", herr)
			}
			if strings.TrimSpace(h) == "" {
				break
			}
			if herr == io.EOF {
				return out
			}
		}
		body := make([]byte, n)
		if _, rerr := io.ReadFull(br, body); rerr != nil {
			t.Fatalf("read body: %v", rerr)
		}
		var r rpcResp
		if err := json.Unmarshal(body, &r); err != nil {
			t.Fatalf("bad response body %q: %v", truncate(string(body), 120), err)
		}
		out = append(out, r)
		if err == io.EOF {
			// Drain any trailing frames already buffered.
			continue
		}
	}
}
