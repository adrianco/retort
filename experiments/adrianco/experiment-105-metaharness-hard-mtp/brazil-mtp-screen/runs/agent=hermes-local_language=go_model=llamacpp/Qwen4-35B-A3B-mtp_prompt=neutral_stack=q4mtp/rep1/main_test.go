package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// End-to-end tests: build the real binary, run it as a subprocess and
// speak MCP to it over stdio, exactly as a client would.

func buildBinary(t *testing.T) string {
	t.Helper()
	bin := filepath.Join(t.TempDir(), "brazilian-soccer-mcp")
	cmd := exec.Command("go", "build", "-o", bin, ".")
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, out)
	}
	return bin
}

func dataDir(t *testing.T) string {
	t.Helper()
	abs, err := filepath.Abs("data/kaggle")
	if err != nil {
		t.Fatalf("abs: %v", err)
	}
	return abs
}

func frameMsg(payload []byte) string {
	return fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(payload), payload)
}

type e2eResp struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  json.RawMessage `json:"result"`
	Error   *struct {
		Code    int    `json:"code"`
		Message string `json:"message"`
	} `json:"error"`
}

// runSession starts the binary, writes the given raw stdin chunks, closes
// stdin and returns all framed responses plus stderr.
func runSession(t *testing.T, bin string, args []string, stdin string) ([]e2eResp, string) {
	t.Helper()
	cmd := exec.Command(bin, args...)
	stdinPipe, err := cmd.StdinPipe()
	if err != nil {
		t.Fatalf("stdin pipe: %v", err)
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		t.Fatalf("stdout pipe: %v", err)
	}
	var stderr bytes.Buffer
	cmd.Stderr = &stderr

	if err := cmd.Start(); err != nil {
		t.Fatalf("start: %v", err)
	}
	go func() {
		_, _ = io.WriteString(stdinPipe, stdin)
		stdinPipe.Close()
	}()

	// Read frames until EOF.
	br := bufio.NewReader(stdout)
	var resps []e2eResp
	for {
		line, rerr := br.ReadString('\n')
		line = strings.TrimRight(line, "\r\n")
		if rerr != nil && rerr != io.EOF {
			t.Fatalf("read header: %v", rerr)
		}
		if line == "" {
			if rerr == io.EOF {
				break
			}
			continue
		}
		if !strings.HasPrefix(line, "Content-Length:") {
			t.Fatalf("unexpected stdout %q", line)
		}
		var n int
		if _, serr := fmt.Sscanf(line, "Content-Length: %d", &n); serr != nil {
			t.Fatalf("bad header %q", line)
		}
		for {
			h, herr := br.ReadString('\n')
			if strings.TrimSpace(h) == "" {
				break
			}
			if herr == io.EOF {
				herr = nil
				break
			}
		}
		body := make([]byte, n)
		if _, berr := io.ReadFull(br, body); berr != nil {
			t.Fatalf("read body: %v", berr)
		}
		var r e2eResp
		if uerr := json.Unmarshal(body, &r); uerr != nil {
			t.Fatalf("bad body %q: %v", string(body), uerr)
		}
		resps = append(resps, r)
		if rerr == io.EOF {
			break
		}
	}

	if werr := cmd.Wait(); werr != nil {
		t.Fatalf("binary exited: %v\nstderr: %s", werr, stderr.String())
	}
	return resps, stderr.String()
}

func TestBinary_Version(t *testing.T) {
	bin := buildBinary(t)
	out, err := exec.Command(bin, "--version").CombinedOutput()
	if err != nil {
		t.Fatalf("--version: %v\n%s", err, out)
	}
	if strings.TrimSpace(string(out)) != "brazilian-soccer-mcp 1.0.0" {
		t.Errorf("--version = %q", strings.TrimSpace(string(out)))
	}
}

func TestBinary_BadDataDir(t *testing.T) {
	bin := buildBinary(t)
	cmd := exec.Command(bin, "--data", "/nonexistent/dir")
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	err := cmd.Run()
	if err == nil {
		t.Fatalf("expected failure with bad --data")
	}
	if !strings.Contains(stderr.String(), "Brasileirao_Matches.csv") {
		t.Errorf("stderr = %q, want mention of the missing file", stderr.String())
	}
}

func TestBinary_MCPSession(t *testing.T) {
	bin := buildBinary(t)

	var stdin strings.Builder
	must := func(v any) {
		b, err := json.Marshal(v)
		if err != nil {
			t.Fatalf("marshal: %v", err)
		}
		stdin.WriteString(frameMsg(b))
	}
	must(map[string]any{"jsonrpc": "2.0", "id": 1, "method": "initialize",
		"params": map[string]any{"protocolVersion": "2024-11-05", "capabilities": map[string]any{}}})
	must(map[string]any{"jsonrpc": "2.0", "method": "notifications/initialized"})
	must(map[string]any{"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
	must(map[string]any{"jsonrpc": "2.0", "id": 3, "method": "tools/call",
		"params": map[string]any{"name": "standings",
			"arguments": map[string]any{"dataset": "brasileirao", "season": 2019}}})
	must(map[string]any{"jsonrpc": "2.0", "id": 4, "method": "tools/call",
		"params": map[string]any{"name": "head_to_head",
			"arguments": map[string]any{"team_a": "Flamengo", "team_b": "Fluminense", "dataset": "brasileirao"}}})

	resps, stderrOut := runSession(t, bin, []string{"--data", dataDir(t)}, stdin.String())

	// Load diagnostics on stderr.
	if !strings.Contains(stderrOut, "loaded 23954 matches") || !strings.Contains(stderrOut, "18207 players") {
		t.Errorf("stderr = %q, want load summary", stderrOut)
	}
	// Four responses (the notification must not produce one).
	if len(resps) != 4 {
		t.Fatalf("got %d responses, want 4: %v", len(resps), resps)
	}
	ids := []string{string(resps[0].ID), string(resps[1].ID), string(resps[2].ID), string(resps[3].ID)}
	if strings.Join(ids, ",") != "1,2,3,4" {
		t.Errorf("ids = %v, want [1 2 3 4]", ids)
	}

	// initialize
	var init struct {
		ProtocolVersion string `json:"protocolVersion"`
		ServerInfo      struct {
			Name string `json:"name"`
		} `json:"serverInfo"`
	}
	if err := json.Unmarshal(resps[0].Result, &init); err != nil {
		t.Fatalf("initialize result: %v", err)
	}
	if init.ProtocolVersion != "2024-11-05" || init.ServerInfo.Name != "brazilian-soccer-mcp" {
		t.Errorf("initialize = %+v", init)
	}

	// tools/list: 13 tools.
	var toolsList struct {
		Tools []map[string]any `json:"tools"`
	}
	if err := json.Unmarshal(resps[1].Result, &toolsList); err != nil {
		t.Fatalf("tools/list result: %v", err)
	}
	if len(toolsList.Tools) != 13 {
		t.Errorf("tools = %d, want 13", len(toolsList.Tools))
	}

	// standings: Flamengo champion on 90 points (unwrapped from content).
	var standingsEnvelope struct {
		Content []struct {
			Text string `json:"text"`
		} `json:"content"`
	}
	if err := json.Unmarshal(resps[2].Result, &standingsEnvelope); err != nil || len(standingsEnvelope.Content) == 0 {
		t.Fatalf("standings envelope: %v", err)
	}
	var standings struct {
		Table []struct {
			Key    string `json:"key"`
			Points int    `json:"points"`
		} `json:"table"`
	}
	if err := json.Unmarshal([]byte(standingsEnvelope.Content[0].Text), &standings); err != nil {
		t.Fatalf("standings payload: %v", err)
	}
	if len(standings.Table) == 0 || standings.Table[0].Key != "flamengo" || standings.Table[0].Points != 90 {
		t.Errorf("standings top = %+v, want flamengo 90", standings.Table)
	}

	// head_to_head: 9/9/4 in 22 (payload wrapped in content[].text).
	var h2hEnvelope struct {
		Content []struct {
			Text string `json:"text"`
		} `json:"content"`
	}
	if err := json.Unmarshal(resps[3].Result, &h2hEnvelope); err != nil || len(h2hEnvelope.Content) == 0 {
		t.Fatalf("head_to_head envelope: %v", err)
	}
	var h2h struct {
		Total int `json:"total_matches"`
		WinsA int `json:"wins_a"`
		WinsB int `json:"wins_b"`
		Draws int `json:"draws"`
	}
	if err := json.Unmarshal([]byte(h2hEnvelope.Content[0].Text), &h2h); err != nil {
		t.Fatalf("head_to_head payload: %v", err)
	}
	if h2h.Total != 22 || h2h.WinsA != 9 || h2h.WinsB != 9 || h2h.Draws != 4 {
		t.Errorf("head_to_head = %+v, want 22 (9/9/4)", h2h)
	}
}

func TestBinary_BareJSONLines(t *testing.T) {
	bin := buildBinary(t)

	// Lenient mode: bare newline-delimited JSON, no framing on input.
	stdin := `{"jsonrpc":"2.0","id":1,"method":"ping"}` + "\n" +
		`{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"top_players","arguments":{"nationality":"Brazil","limit":1}}}` + "\n"

	resps, _ := runSession(t, bin, []string{"--data", dataDir(t)}, stdin)
	if len(resps) != 2 {
		t.Fatalf("got %d responses, want 2", len(resps))
	}
	var top struct {
		Players []struct {
			Name    string `json:"name"`
			Overall int    `json:"overall"`
		} `json:"players"`
	}
	if err := json.Unmarshal(resps[1].Result, &top); err != nil {
		t.Fatalf("top_players result: %v", err)
	}
	// The result envelope wraps the payload in content[].text.
	var envelope struct {
		Content []struct {
			Text string `json:"text"`
		} `json:"content"`
	}
	if err := json.Unmarshal(resps[1].Result, &envelope); err != nil || len(envelope.Content) == 0 {
		t.Fatalf("bad envelope: %v", err)
	}
	if err := json.Unmarshal([]byte(envelope.Content[0].Text), &top); err != nil {
		t.Fatalf("top_players payload: %v", err)
	}
	if len(top.Players) != 1 || top.Players[0].Name != "Neymar Jr" || top.Players[0].Overall != 92 {
		t.Errorf("top player = %+v, want Neymar Jr 92", top.Players)
	}
}
