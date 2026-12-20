package main

import (
	"encoding/json"
	"strings"
	"testing"
)

func call(t *testing.T, srv *MCPServer, id string, method, params string) map[string]any {
	t.Helper()
	resp, ok := srv.Handle([]byte(`{"jsonrpc":"2.0","id":"` + id + `","method":"` + method + `","params":` + params + `}`))
	if !ok {
		t.Fatalf("no response for %s", method)
	}
	var m map[string]any
	if err := json.Unmarshal(resp, &m); err != nil {
		t.Fatalf("bad JSON-RPC response: %s (%v)", resp, err)
	}
	return m
}

func TestMCPInitializeAndNotification(t *testing.T) {
	srv := &MCPServer{store: loadFixture(t), version: "test"}
	r := call(t, srv, "1", "initialize", `{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}`)
	if r["result"].(map[string]any)["serverInfo"].(map[string]any)["name"] != "brazilian-soccer-mcp" {
		t.Fatalf("initialize result = %v", r)
	}
	if _, ok := srv.Handle([]byte(`{"jsonrpc":"2.0","method":"notifications/initialized"}`)); ok {
		t.Error("notification must not get a response")
	}
}

func TestMCPToolsListAndCall(t *testing.T) {
	srv := &MCPServer{store: loadFixture(t), version: "test"}
	r := call(t, srv, "2", "tools/list", `{}`)
	tools := r["result"].(map[string]any)["tools"].([]any)
	if len(tools) < 12 {
		t.Fatalf("got %d tools, want >= 12", len(tools))
	}
	r = call(t, srv, "3", "tools/call", `{"name":"head_to_head","arguments":{"team_a":"Flamengo","team_b":"Fluminense"}}`)
	text := r["result"].(map[string]any)["content"].([]any)[0].(map[string]any)["text"].(string)
	if !strings.Contains(text, "1 wins") || !strings.Contains(text, "1 draws") {
		t.Fatalf("head_to_head text = %q", text)
	}
	r = call(t, srv, "4", "tools/call", `{"name":"ask","arguments":{"question":"Who won the 2019 Brasileirão?"}}`)
	text = r["result"].(map[string]any)["content"].([]any)[0].(map[string]any)["text"].(string)
	if !strings.Contains(text, "Flamengo") || !strings.Contains(text, "Champion") {
		t.Fatalf("ask text = %q", text)
	}
	r = call(t, srv, "5", "tools/call", `{"name":"nope","arguments":{}}`)
	if r["result"].(map[string]any)["isError"] != true {
		t.Fatalf("unknown tool should be isError: %v", r)
	}
	r = call(t, srv, "6", "bogus/method", `{}`)
	if r["error"] == nil {
		t.Fatalf("unknown method should return error: %v", r)
	}
}

func TestMCPResourcesAndPing(t *testing.T) {
	srv := &MCPServer{store: loadFixture(t), version: "test"}
	if r := call(t, srv, "7", "ping", `{}`); r["result"] == nil {
		t.Fatalf("ping: %v", r)
	}
	r := call(t, srv, "8", "resources/read", `{"uri":"data://summary"}`)
	contents := r["result"].(map[string]any)["contents"].([]any)[0].(map[string]any)
	if !strings.Contains(contents["text"].(string), `"match_count": 10`) {
		t.Fatalf("summary = %v", contents)
	}
}

func TestRealDataLoads(t *testing.T) {
	s, err := Load("data/kaggle")
	if err != nil {
		t.Skipf("real data not present: %v", err)
	}
	if len(s.Matches) < 17000 {
		t.Fatalf("real matches = %d, want >= 17000 after cross-file dedup", len(s.Matches))
	}
	if len(s.Players) < 18000 {
		t.Fatalf("real players = %d, want >= 18000", len(s.Players))
	}
	h := s.HeadToHead("Flamengo", "Fluminense")
	if h.Matches == 0 {
		t.Error("expected Flamengo-Fluminense matches in real data")
	}
	if ps := s.SearchPlayers(PlayerQuery{Nationality: "Brazil", Limit: 1}); len(ps) == 0 || ps[0].Name != "Neymar Jr" {
		t.Fatalf("top Brazilian player = %+v", ps)
	}
	if st := s.Standings("Brasileirão", 2019); len(st) == 0 || st[0].Team != "Flamengo" || st[0].Points != 90 {
		t.Fatalf("2019 standings top = %+v (expected Flamengo champion, 90 pts)", st[:min(1, len(st))])
	}
}
