package mcp

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"io"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"

	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/query"
)

var (
	once       sync.Once
	testServer *Server
	srvErr     error
)

func testServerInstance(t *testing.T) *Server {
	t.Helper()
	once.Do(func() {
		_, thisFile, _, ok := runtime.Caller(0)
		if !ok {
			srvErr = errNoCaller{}
			return
		}
		root := filepath.Join(filepath.Dir(thisFile), "..")
		ds, err := dataset.LoadAll(filepath.Join(root, "data", "kaggle"))
		if err != nil {
			srvErr = err
			return
		}
		testServer = NewServer(query.NewEngine(ds))
	})
	if srvErr != nil {
		t.Fatalf("server setup failed: %v", srvErr)
	}
	return testServer
}

type errNoCaller struct{}

func (errNoCaller) Error() string { return "cannot resolve caller path" }

// session drives a Server over in-memory pipes and collects responses.
type session struct {
	t    *testing.T
	w    *io.PipeWriter
	r    *io.PipeReader
	scan *bufio.Scanner
}

func newSession(t *testing.T) *session {
	t.Helper()
	s := testServerInstance(t)
	pr, pw := io.Pipe() // client -> server stdin
	sr, sw := io.Pipe() // server stdout -> client

	ctx, cancel := context.WithCancel(context.Background())
	t.Cleanup(func() {
		cancel()
		pw.Close()
	})
	go func() { _ = s.Serve(ctx, pr, sw) }()

	scan := bufio.NewScanner(sr)
	scan.Buffer(make([]byte, 0, 64*1024), 16*1024*1024)
	return &session{t: t, w: pw, r: pr, scan: scan}
}

func (s *session) send(msg string) {
	s.t.Helper()
	if _, err := io.WriteString(s.w, msg+"\n"); err != nil {
		s.t.Fatalf("write: %v", err)
	}
}

func (s *session) sendJSON(v any) {
	s.t.Helper()
	b, err := json.Marshal(v)
	if err != nil {
		s.t.Fatalf("marshal: %v", err)
	}
	s.send(string(b))
}

// recv reads the next response line with a timeout guard.
func (s *session) recv() map[string]any {
	s.t.Helper()
	got := make(chan string, 1)
	go func() {
		if s.scan.Scan() {
			got <- s.scan.Text()
		} else {
			got <- ""
		}
	}()
	select {
	case line := <-got:
		if line == "" {
			s.t.Fatal("server closed the stream unexpectedly")
		}
		var m map[string]any
		if err := json.Unmarshal([]byte(line), &m); err != nil {
			s.t.Fatalf("invalid JSON response %q: %v", line, err)
		}
		return m
	case <-time.After(10 * time.Second):
		s.t.Fatal("timed out waiting for response")
		return nil
	}
}

func (s *session) request(id int, method string, params any) map[string]any {
	s.t.Helper()
	msg := map[string]any{"jsonrpc": "2.0", "id": id, "method": method}
	if params != nil {
		msg["params"] = params
	}
	s.sendJSON(msg)
	return s.recv()
}

func (s *session) notification(method string, params any) {
	s.t.Helper()
	msg := map[string]any{"jsonrpc": "2.0", "method": method}
	if params != nil {
		msg["params"] = params
	}
	s.sendJSON(msg)
}

func TestInitializeHandshake(t *testing.T) {
	s := newSession(t)
	resp := s.request(1, "initialize", map[string]any{
		"protocolVersion": "2025-06-18",
		"capabilities":    map[string]any{},
		"clientInfo":      map[string]any{"name": "test", "version": "0"},
	})
	result, ok := resp["result"].(map[string]any)
	if !ok {
		t.Fatalf("expected result, got %v", resp)
	}
	if result["protocolVersion"] != "2025-06-18" {
		t.Errorf("protocolVersion = %v", result["protocolVersion"])
	}
	info, _ := result["serverInfo"].(map[string]any)
	if info == nil || info["name"] != ServerName {
		t.Errorf("serverInfo = %v", result["serverInfo"])
	}
	caps, _ := result["capabilities"].(map[string]any)
	if caps == nil || caps["tools"] == nil {
		t.Errorf("missing tools capability: %v", result["capabilities"])
	}
	instr, _ := result["instructions"].(string)
	if !strings.Contains(instr, "Brasileirão") {
		t.Errorf("instructions should describe the dataset: %q", instr[:min(80, len(instr))])
	}

	// The initialized notification must NOT produce a response; the next
	// request's response proves no extra message was emitted.
	s.notification("notifications/initialized", nil)
	resp2 := s.request(2, "ping", nil)
	if id, _ := resp2["id"].(float64); id != 2 {
		t.Errorf("expected ping response id=2 (notification must be silent), got %v", resp2)
	}
}

func TestInitializeVersionNegotiation(t *testing.T) {
	s := newSession(t)
	// Old version supported -> echoed back.
	resp := s.request(1, "initialize", map[string]any{"protocolVersion": "2024-11-05"})
	result := resp["result"].(map[string]any)
	if result["protocolVersion"] != "2024-11-05" {
		t.Errorf("expected echoed 2024-11-05, got %v", result["protocolVersion"])
	}
	// Unknown version -> latest supported.
	resp2 := s.request(2, "initialize", map[string]any{"protocolVersion": "1999-01-01"})
	result2 := resp2["result"].(map[string]any)
	if result2["protocolVersion"] != ProtocolVersionLatest {
		t.Errorf("expected %s, got %v", ProtocolVersionLatest, result2["protocolVersion"])
	}
}

func TestToolsList(t *testing.T) {
	s := newSession(t)
	resp := s.request(1, "tools/list", nil)
	result := resp["result"].(map[string]any)
	tools, ok := result["tools"].([]any)
	if !ok {
		t.Fatalf("expected tools array: %v", result)
	}
	if len(tools) != len(toolDefs) {
		t.Errorf("tools/list returned %d tools, registry has %d", len(tools), len(toolDefs))
	}
	seen := map[string]bool{}
	for _, tl := range tools {
		tool := tl.(map[string]any)
		name, _ := tool["name"].(string)
		desc, _ := tool["description"].(string)
		schema, ok := tool["inputSchema"].(map[string]any)
		if name == "" || desc == "" || !ok {
			t.Errorf("tool entry incomplete: %v", tool)
		}
		if seen[name] {
			t.Errorf("duplicate tool name %q", name)
		}
		seen[name] = true
		if schema["type"] != "object" {
			t.Errorf("tool %q inputSchema.type = %v", name, schema["type"])
		}
	}
	for _, want := range []string{"search_matches", "head_to_head", "team_stats", "standings", "search_players", "get_player", "competition_stats", "biggest_wins", "list_competitions", "list_teams", "graph_summary"} {
		if !seen[want] {
			t.Errorf("missing tool %q", want)
		}
	}
}

func TestToolsCallSuccess(t *testing.T) {
	s := newSession(t)
	cases := []struct {
		tool string
		args map[string]any
		want string
	}{
		{"list_competitions", map[string]any{}, "Copa do Brasil"},
		{"standings", map[string]any{"competition": "brasileirao", "season": 2019}, "Flamengo"},
		{"search_matches", map[string]any{"team": "Flamengo", "season": 2019, "limit": 5}, "Flamengo"},
		{"head_to_head", map[string]any{"team_a": "Palmeiras", "team_b": "Santos"}, "head-to-head"},
		{"team_stats", map[string]any{"team": "Corinthians", "competition": "brasileirao", "season": 2022, "scope": "home"}, "Corinthians"},
		{"search_players", map[string]any{"nationality": "Brazil", "limit": 3}, "Brazil"},
		{"get_player", map[string]any{"name_or_id": "Neymar Jr"}, "Neymar"},
		{"competition_stats", map[string]any{"competition": "brasileirao", "season": 2019}, "Brasileirão"},
		{"biggest_wins", map[string]any{"limit": 3}, "Biggest victories"},
		{"graph_summary", map[string]any{}, "Knowledge graph summary"},
		{"list_teams", map[string]any{"limit": 5}, "All teams in dataset"},
	}
	for i, c := range cases {
		resp := s.request(i+1, "tools/call", map[string]any{"name": c.tool, "arguments": c.args})
		result, ok := resp["result"].(map[string]any)
		if !ok {
			t.Errorf("%s: expected result, got %v", c.tool, resp)
			continue
		}
		if errFlag, _ := result["isError"].(bool); errFlag {
			t.Errorf("%s: unexpected isError", c.tool)
		}
		content, _ := result["content"].([]any)
		if len(content) == 0 {
			t.Errorf("%s: empty content", c.tool)
			continue
		}
		item := content[0].(map[string]any)
		text, _ := item["text"].(string)
		if item["type"] != "text" {
			t.Errorf("%s: content type = %v", c.tool, item["type"])
		}
		if !strings.Contains(text, c.want) {
			t.Errorf("%s: output missing %q; got: %.120s", c.tool, c.want, text)
		}
	}
}

func TestToolsCallErrors(t *testing.T) {
	s := newSession(t)
	// Unknown tool -> JSON-RPC error.
	resp := s.request(1, "tools/call", map[string]any{"name": "no_such_tool"})
	if resp["error"] == nil {
		t.Errorf("expected error for unknown tool, got %v", resp)
	} else {
		e := resp["error"].(map[string]any)
		if code, _ := e["code"].(float64); code != CodeInvalidParams {
			t.Errorf("error code = %v, want %d", e["code"], CodeInvalidParams)
		}
	}
	// Missing required argument -> isError result (model-readable).
	resp2 := s.request(2, "tools/call", map[string]any{"name": "standings", "arguments": map[string]any{"competition": "brasileirao"}})
	result := resp2["result"].(map[string]any)
	if errFlag, _ := result["isError"].(bool); !errFlag {
		t.Errorf("expected isError for standings without season: %v", result)
	}
	// Unknown team -> isError with guidance.
	resp3 := s.request(3, "tools/call", map[string]any{"name": "head_to_head", "arguments": map[string]any{"team_a": "Flamengo", "team_b": "XYZZZ"}})
	result3 := resp3["result"].(map[string]any)
	if errFlag, _ := result3["isError"].(bool); !errFlag {
		t.Errorf("expected isError for unknown team")
	}
	content := result3["content"].([]any)
	text := content[0].(map[string]any)["text"].(string)
	if !strings.Contains(strings.ToLower(text), "team") {
		t.Errorf("error text should mention teams: %q", text)
	}
}

func TestResources(t *testing.T) {
	s := newSession(t)
	resp := s.request(1, "resources/list", nil)
	result := resp["result"].(map[string]any)
	list, ok := result["resources"].([]any)
	if !ok || len(list) < 3 {
		t.Fatalf("expected >=3 resources: %v", result)
	}
	// Read each resource.
	for _, lr := range list {
		r := lr.(map[string]any)
		uri, _ := r["uri"].(string)
		rr := s.request(2, "resources/read", map[string]any{"uri": uri})
		res := rr["result"].(map[string]any)
		contents := res["contents"].([]any)
		if len(contents) == 0 {
			t.Errorf("resource %s: empty contents", uri)
			continue
		}
		c := contents[0].(map[string]any)
		text, _ := c["text"].(string)
		if len(text) == 0 {
			t.Errorf("resource %s: empty text", uri)
		}
		if c["uri"] != uri {
			t.Errorf("resource read returned uri %v", c["uri"])
		}
	}
	// Unknown resource -> error.
	rr := s.request(3, "resources/read", map[string]any{"uri": "brasilsoccer://nope"})
	if rr["error"] == nil {
		t.Error("expected error for unknown resource")
	}
}

func TestProtocolErrors(t *testing.T) {
	s := newSession(t)
	// Unknown method.
	resp := s.request(1, "bogus/method", nil)
	e, ok := resp["error"].(map[string]any)
	if !ok {
		t.Fatalf("expected error: %v", resp)
	}
	if code, _ := e["code"].(float64); code != CodeMethodNotFound {
		t.Errorf("code = %v, want %d", e["code"], CodeMethodNotFound)
	}
	// Malformed JSON line -> parse error, stream continues.
	s.send("{not json")
	resp2 := s.recv()
	e2, ok := resp2["error"].(map[string]any)
	if !ok {
		t.Fatalf("expected parse error: %v", resp2)
	}
	if code, _ := e2["code"].(float64); code != CodeParseError {
		t.Errorf("code = %v, want %d", e2["code"], CodeParseError)
	}
	// Server still alive.
	resp3 := s.request(2, "ping", nil)
	if resp3["error"] != nil {
		t.Errorf("server should still work: %v", resp3)
	}
	// Unknown notification -> ignored (no response), verified by the next
	// request getting its own response.
	s.notification("notifications/some-unknown-thing", nil)
	resp4 := s.request(3, "ping", nil)
	if id, _ := resp4["id"].(float64); id != 3 {
		t.Errorf("expected id=3 response after unknown notification, got %v", resp4)
	}
}

func TestStringArgumentsTolerated(t *testing.T) {
	s := newSession(t)
	// JSON arguments may arrive with numbers as strings; the server must cope.
	resp := s.request(1, "tools/call", map[string]any{
		"name":      "standings",
		"arguments": map[string]any{"competition": "brasileirao", "season": "2019"},
	})
	result := resp["result"].(map[string]any)
	if errFlag, _ := result["isError"].(bool); errFlag {
		t.Errorf("string season should be tolerated: %v", result)
	}
	content := result["content"].([]any)
	text := content[0].(map[string]any)["text"].(string)
	if !strings.Contains(text, "Flamengo") {
		t.Errorf("expected standings output: %.100s", text)
	}
}

func TestServerStopsAtEOF(t *testing.T) {
	s := testServerInstance(t)
	pr, pw := io.Pipe()
	var out bytes.Buffer
	ctx, cancel := context.WithCancel(context.Background())
	cancel() // already cancelled: Serve must return promptly
	done := make(chan error, 1)
	go func() { done <- s.Serve(ctx, pr, &out) }()
	select {
	case err := <-done:
		if err != nil && err != context.Canceled {
			t.Errorf("Serve returned %v", err)
		}
	case <-time.After(2 * time.Second):
		t.Error("Serve did not return after context cancellation")
	}
	pw.Close()
}
