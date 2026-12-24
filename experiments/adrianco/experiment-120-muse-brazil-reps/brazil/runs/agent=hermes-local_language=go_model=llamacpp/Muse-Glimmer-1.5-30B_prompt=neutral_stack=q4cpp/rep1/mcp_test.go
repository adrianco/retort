package main

import (
	"bufio"
	"encoding/json"
	"strings"
	"testing"
)

func rpc(id int, method string, params any) string {
	p, _ := json.Marshal(params)
	return `{"jsonrpc":"2.0","id":` + itoa(id) + `,"method":"` + method + `","params":` + string(p) + `}`
}

func itoa(n int) string {
	if n == 0 {
		return "0"
	}
	var b []byte
	for n > 0 {
		b = append([]byte{byte('0' + n%10)}, b...)
		n /= 10
	}
	return string(b)
}

func TestMCPInitializeAndToolsList(t *testing.T) {
	s := fixtureStore()
	resp := s.handleRequest(rpcRequest{ID: json.RawMessage("1"), Method: "initialize", Params: json.RawMessage(`{"protocolVersion":"2024-11-05"}`)})
	if resp == nil || resp.Result == nil {
		t.Fatal("initialize returned no result")
	}
	resp = s.handleRequest(rpcRequest{ID: json.RawMessage("2"), Method: "tools/list"})
	if resp == nil || resp.Result == nil {
		t.Fatal("tools/list returned no result")
	}
	b, _ := json.Marshal(resp.Result)
	for _, name := range []string{"search_matches", "head_to_head", "team_stats", "standings", "search_players", "competition_stats", "ask"} {
		if !strings.Contains(string(b), `"name":"`+name+`"`) {
			t.Errorf("tools/list missing %s", name)
		}
	}
}

func TestMCPNotificationsAndUnknown(t *testing.T) {
	s := fixtureStore()
	if resp := s.handleRequest(rpcRequest{Method: "notifications/initialized"}); resp != nil {
		t.Fatal("notification must not get a response")
	}
	resp := s.handleRequest(rpcRequest{ID: json.RawMessage("9"), Method: "nope"})
	if resp == nil || resp.Error == nil || resp.Error.Code != -32601 {
		t.Fatalf("unknown method: %+v", resp)
	}
}

func TestMCPToolCalls(t *testing.T) {
	s := fixtureStore()
	call := func(name string, args any) map[string]any {
		t.Helper()
		p, _ := json.Marshal(map[string]any{"name": name, "arguments": args})
		resp := s.handleRequest(rpcRequest{ID: json.RawMessage("1"), Method: "tools/call", Params: p})
		if resp == nil || resp.Error != nil {
			t.Fatalf("call %s: %+v", name, resp)
		}
		res, _ := resp.Result.(map[string]any)
		return res
	}
	if res := call("head_to_head", map[string]any{"team_a": "Flamengo", "team_b": "Fluminense"}); res["structuredContent"] == nil {
		t.Fatal("head_to_head missing structuredContent")
	}
	if res := call("ask", map[string]any{"question": "Show me all Flamengo vs Fluminense matches"}); !strings.Contains(res["content"].([]map[string]any)[0]["text"].(string), "wins") {
		t.Fatalf("ask answer: %v", res)
	}
	if _, err := s.callTool("ask", map[string]any{}); err == nil {
		t.Fatal("ask without question should error")
	}
}

func TestStdioRoundTrip(t *testing.T) {
	s := fixtureStore()
	in := strings.NewReader(rpc(1, "initialize", map[string]any{"protocolVersion": "2024-11-05"}) + "\n" +
		`{"jsonrpc":"2.0","method":"notifications/initialized"}` + "\n" +
		rpc(2, "ping", map[string]any{}) + "\n")
	var out strings.Builder
	serveStdio(s, in, &out)
	lines := strings.Split(strings.TrimSpace(out.String()), "\n")
	if len(lines) != 2 { // notification gets no reply
		t.Fatalf("want 2 responses, got %d: %s", len(lines), out.String())
	}
	sc := bufio.NewScanner(strings.NewReader(out.String()))
	for sc.Scan() {
		var d map[string]any
		if err := json.Unmarshal([]byte(sc.Text()), &d); err != nil {
			t.Fatal(err)
		}
		if d["error"] != nil {
			t.Fatalf("error response: %s", sc.Text())
		}
	}
}
