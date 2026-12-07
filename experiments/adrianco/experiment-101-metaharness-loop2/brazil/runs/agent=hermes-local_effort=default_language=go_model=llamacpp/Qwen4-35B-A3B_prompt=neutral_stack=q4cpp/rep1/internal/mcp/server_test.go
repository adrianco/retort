package mcp

import (
	"bytes"
	"encoding/json"
	"strings"
	"sync"
	"testing"

	"brazilian-soccer-mcp/internal/store"
)

var (
	once    sync.Once
	testSt  *store.Store
	loadErr error
)

func testStore(t *testing.T) *store.Store {
	t.Helper()
	once.Do(func() {
		testSt, loadErr = store.Load("../../data/kaggle")
	})
	if loadErr != nil {
		t.Fatalf("loading datasets: %v", loadErr)
	}
	return testSt
}

// newTestServer wires a server over in-memory buffers.
func newTestServer(t *testing.T) (*Server, *bytes.Buffer, *bytes.Buffer) {
	t.Helper()
	out := &bytes.Buffer{}
	errOut := &bytes.Buffer{}
	return NewServer(testStore(t), out, errOut), out, errOut
}

// rpc performs one JSON-RPC round trip and decodes the response.
func rpc(t *testing.T, srv *Server, out *bytes.Buffer, req string) RPCResponse {
	t.Helper()
	in := strings.NewReader(req + "\n")
	if err := srv.Serve(in); err != nil {
		t.Fatalf("serve: %v", err)
	}
	line := out.String()
	out.Reset()
	if strings.TrimSpace(line) == "" {
		t.Fatalf("no response for request: %s", req)
	}
	var resp RPCResponse
	if err := json.Unmarshal([]byte(strings.TrimSpace(line)), &resp); err != nil {
		t.Fatalf("decoding response %q: %v", line, err)
	}
	return resp
}

func TestInitialize(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}`)
	if resp.Error != nil {
		t.Fatalf("initialize error: %+v", resp.Error)
	}
	data, _ := json.Marshal(resp.Result)
	var res InitializeResult
	if err := json.Unmarshal(data, &res); err != nil {
		t.Fatal(err)
	}
	if res.ProtocolVersion != "2024-11-05" {
		t.Errorf("protocolVersion = %q", res.ProtocolVersion)
	}
	if res.ServerInfo.Name != ServerName || res.ServerInfo.Version == "" {
		t.Errorf("serverInfo = %+v", res.ServerInfo)
	}
	if res.Capabilities["tools"] == nil {
		t.Error("missing tools capability")
	}
	if res.Instructions == "" {
		t.Error("missing instructions")
	}
}

func TestInitializeVersionNegotiation(t *testing.T) {
	srv, out, _ := newTestServer(t)
	// A newer client version we support is echoed back.
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}`)
	data, _ := json.Marshal(resp.Result)
	var res InitializeResult
	json.Unmarshal(data, &res)
	if res.ProtocolVersion != "2025-06-18" {
		t.Errorf("expected echoed version 2025-06-18, got %q", res.ProtocolVersion)
	}
	// An unknown version falls back to ours.
	resp = rpc(t, srv, out, `{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}`)
	data, _ = json.Marshal(resp.Result)
	res = InitializeResult{}
	json.Unmarshal(data, &res)
	if res.ProtocolVersion != ProtocolVersion {
		t.Errorf("expected fallback to %q, got %q", ProtocolVersion, res.ProtocolVersion)
	}
}

func TestToolsList(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/list"}`)
	if resp.Error != nil {
		t.Fatalf("tools/list error: %+v", resp.Error)
	}
	data, _ := json.Marshal(resp.Result)
	var res ToolListResult
	if err := json.Unmarshal(data, &res); err != nil {
		t.Fatal(err)
	}
	if len(res.Tools) != len(ToolNames()) {
		t.Errorf("tools/list returned %d tools, want %d", len(res.Tools), len(ToolNames()))
	}
	seen := map[string]bool{}
	for _, tool := range res.Tools {
		if tool.Name == "" || tool.Description == "" {
			t.Errorf("tool %+v missing name/description", tool)
		}
		if tool.InputSchema == nil {
			t.Errorf("tool %s missing inputSchema", tool.Name)
		}
		seen[tool.Name] = true
	}
	for _, name := range ToolNames() {
		if !seen[name] {
			t.Errorf("tool %s missing from tools/list", name)
		}
	}
}

func TestToolsCallStandings(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_standings","arguments":{"competition":"Brasileirao","season":2019}}}`)
	if resp.Error != nil {
		t.Fatalf("tools/call error: %+v", resp.Error)
	}
	data, _ := json.Marshal(resp.Result)
	var res CallToolResult
	json.Unmarshal(data, &res)
	if res.IsError {
		t.Fatalf("tool reported error: %s", res.Content[0].Text)
	}
	text := res.Content[0].Text
	// The spec's worked example.
	for _, want := range []string{
		"2019 Brasileirão Final Standings (calculated from matches):",
		"1. Flamengo - 90 pts (28W, 6D, 4L) - Champion",
		"2. Santos - 74 pts (22W, 8D, 8L)",
		"3. Palmeiras - 74 pts (21W, 11D, 6L)",
	} {
		if !strings.Contains(text, want) {
			t.Errorf("standings output missing %q\ngot:\n%s", want, text)
		}
	}
}

func TestToolsCallH2HDerbyAnnotation(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"head_to_head","arguments":{"team_a":"Flamengo","team_b":"Fluminense","limit":2}}}`)
	data, _ := json.Marshal(resp.Result)
	var res CallToolResult
	json.Unmarshal(data, &res)
	text := res.Content[0].Text
	// Spec example format: "Flamengo vs Fluminense (Fla-Flu derby):"
	if !strings.Contains(text, "Flamengo vs Fluminense (Fla-Flu derby):") {
		t.Errorf("missing derby-annotated header, got:\n%s", text)
	}
	if !strings.Contains(text, "Head-to-head in dataset: Flamengo") {
		t.Errorf("missing head-to-head summary line, got:\n%s", text)
	}
	if !strings.Contains(text, "more matches in dataset") {
		t.Errorf("missing truncation note, got:\n%s", text)
	}
}

func TestToolsCallStringArguments(t *testing.T) {
	srv, out, _ := newTestServer(t)
	// Numbers arriving as strings must still work (tolerant argument parsing).
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_standings","arguments":{"season":"2019"}}}`)
	data, _ := json.Marshal(resp.Result)
	var res CallToolResult
	json.Unmarshal(data, &res)
	if res.IsError {
		t.Fatalf("string season arg failed: %s", res.Content[0].Text)
	}
	if !strings.Contains(res.Content[0].Text, "Flamengo - 90 pts") {
		t.Errorf("unexpected standings output:\n%s", res.Content[0].Text)
	}
}

func TestUnknownMethod(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"bogus/method"}`)
	if resp.Error == nil || resp.Error.Code != CodeMethodNotFound {
		t.Fatalf("expected %d error, got %+v", CodeMethodNotFound, resp.Error)
	}
}

func TestParseError(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{not json}`)
	if resp.Error == nil || resp.Error.Code != CodeParseError {
		t.Fatalf("expected %d error, got %+v", CodeParseError, resp.Error)
	}
}

func TestNotificationGetsNoResponse(t *testing.T) {
	srv, out, _ := newTestServer(t)
	in := strings.NewReader("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
	if err := srv.Serve(in); err != nil {
		t.Fatal(err)
	}
	if out.Len() != 0 {
		t.Errorf("notification must not produce a response, got %q", out.String())
	}
}

func TestUnknownTool(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"no_such_tool","arguments":{}}}`)
	if resp.Error == nil {
		t.Fatal("expected an error for unknown tool")
	}
	if !strings.Contains(resp.Error.Message, "no_such_tool") {
		t.Errorf("error should name the tool: %s", resp.Error.Message)
	}
}

func TestToolLevelErrorIsIsErrorResult(t *testing.T) {
	srv, out, _ := newTestServer(t)
	// Missing required argument: tool failure is reported as isError result,
	// per MCP (not a JSON-RPC error).
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_team_record","arguments":{}}}`)
	if resp.Error != nil {
		t.Fatalf("expected a result, got RPC error %+v", resp.Error)
	}
	data, _ := json.Marshal(resp.Result)
	var res CallToolResult
	json.Unmarshal(data, &res)
	if !res.IsError {
		t.Error("expected isError=true for missing required argument")
	}
	if !strings.Contains(res.Content[0].Text, "team") {
		t.Errorf("error should mention the missing argument: %s", res.Content[0].Text)
	}
}

func TestResourcesAndPromptsList(t *testing.T) {
	srv, out, _ := newTestServer(t)
	for _, method := range []string{"resources/list", "prompts/list"} {
		resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":1,"method":"`+method+`"}`)
		if resp.Error != nil {
			t.Errorf("%s error: %+v", method, resp.Error)
		}
	}
}

func TestPing(t *testing.T) {
	srv, out, _ := newTestServer(t)
	resp := rpc(t, srv, out, `{"jsonrpc":"2.0","id":7,"method":"ping"}`)
	if resp.Error != nil {
		t.Errorf("ping error: %+v", resp.Error)
	}
}
