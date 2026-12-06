package mcp

import (
	"encoding/json"
	"strings"
	"testing"
	"time"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/query"
)

func testServer() *Server {
	m1 := model.Match{Competition: model.CompBrasileirao, Season: 2023, Date: time.Date(2023, 1, 10, 0, 0, 0, 0, time.UTC),
		HomeTeam: "Palmeiras-SP", AwayTeam: "Flamengo-RJ", HomeGoals: 2, AwayGoals: 0, Source: "Brasileirao_Matches.csv",
		HomeKey: "palmeiras", AwayKey: "flamengo"}
	m2 := model.Match{Competition: model.CompBrasileirao, Season: 2023, Date: time.Date(2023, 4, 10, 0, 0, 0, 0, time.UTC),
		HomeTeam: "Flamengo-RJ", AwayTeam: "Palmeiras-SP", HomeGoals: 1, AwayGoals: 1, Source: "Brasileirao_Matches.csv",
		HomeKey: "flamengo", AwayKey: "palmeiras"}
	players := []model.Player{
		{ID: "1", Name: "Gabriel Barbosa", Nationality: "Brazil", Overall: 85, Potential: 90, Club: "Flamengo", Position: "ST"},
	}
	return New(query.New([]model.Match{m1, m2}, players))
}

type rpcRespMap struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  json.RawMessage `json:"result"`
	Error   *struct {
		Code    int    `json:"code"`
		Message string `json:"message"`
	} `json:"error"`
}

func call(t *testing.T, s *Server, msg string) rpcRespMap {
	t.Helper()
	resp := s.HandleMessage([]byte(msg))
	if resp == nil {
		t.Fatalf("expected response for %s", msg)
	}
	var out rpcRespMap
	if err := json.Unmarshal(resp, &out); err != nil {
		t.Fatalf("unmarshal response: %v (%s)", err, resp)
	}
	return out
}

func TestInitialize(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}`)
	if r.Error != nil {
		t.Fatalf("error: %+v", r.Error)
	}
	var res struct {
		ProtocolVersion string         `json:"protocolVersion"`
		Capabilities    map[string]any `json:"capabilities"`
		ServerInfo      struct {
			Name    string `json:"name"`
			Version string `json:"version"`
		} `json:"serverInfo"`
	}
	if err := json.Unmarshal(r.Result, &res); err != nil {
		t.Fatal(err)
	}
	if res.ProtocolVersion != ProtocolVersion {
		t.Errorf("protocolVersion = %q", res.ProtocolVersion)
	}
	if _, ok := res.Capabilities["tools"]; !ok {
		t.Errorf("missing tools capability")
	}
	if res.ServerInfo.Name != "brazilian-soccer-mcp" {
		t.Errorf("serverInfo = %+v", res.ServerInfo)
	}
}

func TestToolsList(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":2,"method":"tools/list"}`)
	var res struct {
		Tools []ToolDef `json:"tools"`
	}
	if err := json.Unmarshal(r.Result, &res); err != nil {
		t.Fatal(err)
	}
	want := []string{"search_matches", "head_to_head", "team_stats", "standings",
		"league_stats", "biggest_wins", "search_players", "get_player", "list_teams", "list_competitions"}
	if len(res.Tools) != len(want) {
		t.Fatalf("tool count = %d, want %d", len(res.Tools), len(want))
	}
	names := map[string]bool{}
	for _, tool := range res.Tools {
		names[tool.Name] = true
		if tool.Description == "" {
			t.Errorf("tool %s has no description", tool.Name)
		}
	}
	for _, w := range want {
		if !names[w] {
			t.Errorf("missing tool %q", w)
		}
	}
}

func toolText(t *testing.T, r rpcRespMap) (string, bool) {
	t.Helper()
	var res struct {
		Content []contentItem `json:"content"`
		IsError bool          `json:"isError"`
	}
	if err := json.Unmarshal(r.Result, &res); err != nil {
		t.Fatal(err)
	}
	if len(res.Content) == 0 {
		t.Fatalf("no content in result: %s", r.Result)
	}
	return res.Content[0].Text, res.IsError
}

func TestToolCallSearchMatches(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_matches","arguments":{"team":"Palmeiras","season":2023}}}`)
	text, isErr := toolText(t, r)
	if isErr {
		t.Fatalf("tool error: %s", text)
	}
	if !strings.Contains(text, "2023-01-10") || !strings.Contains(text, "Palmeiras-SP") {
		t.Errorf("unexpected result: %s", text)
	}
	if !strings.Contains(text, "Flamengo-RJ") {
		t.Errorf("missing opponent in result: %s", text)
	}
}

func TestToolCallStandings(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"standings","arguments":{"competition":"Brasileirao","season":2023}}}`)
	text, isErr := toolText(t, r)
	if isErr {
		t.Fatalf("tool error: %s", text)
	}
	if !strings.Contains(text, "Palmeiras-SP") || !strings.Contains(text, `"points": 4`) {
		t.Errorf("unexpected standings: %s", text)
	}
}

func TestToolCallMissingRequiredArg(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"head_to_head","arguments":{}}}`)
	text, isErr := toolText(t, r)
	if !isErr {
		t.Fatalf("expected isError for missing args, got: %s", text)
	}
	if !strings.Contains(text, "required") {
		t.Errorf("error text = %s", text)
	}
}

func TestUnknownToolIsProtocolError(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"nope","arguments":{}}}`)
	if r.Error == nil || r.Error.Code != -32602 {
		t.Fatalf("expected -32602, got %+v", r.Error)
	}
}

func TestPingAndNotification(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":7,"method":"ping"}`)
	if r.Error != nil {
		t.Errorf("ping error: %+v", r.Error)
	}
	// Notification: no response expected.
	if resp := s.HandleMessage([]byte(`{"jsonrpc":"2.0","method":"notifications/initialized"}`)); resp != nil {
		t.Errorf("notification should produce no response, got %s", resp)
	}
}

func TestMalformedAndUnknownMethod(t *testing.T) {
	s := testServer()
	r := call(t, s, `{not json`)
	if r.Error == nil || r.Error.Code != -32700 {
		t.Fatalf("expected parse error -32700, got %+v", r.Error)
	}
	r = call(t, s, `{"jsonrpc":"2.0","id":8,"method":"bogus/method"}`)
	if r.Error == nil || r.Error.Code != -32601 {
		t.Fatalf("expected -32601, got %+v", r.Error)
	}
	// Empty input produces nothing.
	if resp := s.HandleMessage([]byte("  \n")); resp != nil {
		t.Errorf("empty input should produce nothing, got %s", resp)
	}
}

func TestToolCallGetPlayer(t *testing.T) {
	s := testServer()
	r := call(t, s, `{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"get_player","arguments":{"name":"Gabriel Barbosa"}}}`)
	text, isErr := toolText(t, r)
	if isErr {
		t.Fatalf("tool error: %s", text)
	}
	if !strings.Contains(text, "Gabriel Barbosa") || !strings.Contains(text, `"overall": 85`) {
		t.Errorf("unexpected player result: %s", text)
	}
}
