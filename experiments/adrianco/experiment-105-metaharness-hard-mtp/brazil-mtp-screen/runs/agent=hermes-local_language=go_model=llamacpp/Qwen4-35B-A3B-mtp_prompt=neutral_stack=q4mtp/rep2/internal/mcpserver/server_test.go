package mcpserver

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/modelcontextprotocol/go-sdk/mcp"

	"brazilian-soccer-mcp/internal/store"
)

// newTestServer builds the MCP server over the real datasets and connects an
// in-memory client, returning both sessions. Tests skip when the datasets are
// not available.
func newTestServer(t *testing.T) (*mcp.ClientSession, func()) {
	t.Helper()
	dir, err := findDataDir()
	if err != nil {
		t.Skip("data/kaggle datasets not found; skipping MCP integration test")
	}
	st, err := store.NewStore(dir)
	if err != nil {
		t.Fatalf("loading store: %v", err)
	}
	srv := New(st)

	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	serverTransport, clientTransport := mcp.NewInMemoryTransports()
	serverSession, err := srv.Connect(ctx, serverTransport, nil)
	if err != nil {
		t.Fatalf("server connect: %v", err)
	}
	client := mcp.NewClient(&mcp.Implementation{Name: "mcpserver-test", Version: "1.0"}, nil)
	clientSession, err := client.Connect(ctx, clientTransport, nil)
	if err != nil {
		t.Fatalf("client connect: %v", err)
	}
	cleanup := func() {
		_ = clientSession.Close()
		_ = serverSession.Wait()
		cancel()
	}
	return clientSession, cleanup
}

func findDataDir() (string, error) {
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for i := 0; i < 10; i++ {
		candidate := filepath.Join(dir, "data", "kaggle")
		if fi, err := os.Stat(filepath.Join(candidate, "Brasileirao_Matches.csv")); err == nil && !fi.IsDir() {
			return candidate, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	return "", os.ErrNotExist
}

func TestHandshake(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := cs.InitializeResult()
	if res == nil {
		t.Fatal("no initialize result")
	}
	if res.ServerInfo.Name != ServerName || res.ServerInfo.Version != ServerVersion {
		t.Errorf("serverInfo = %+v, want %s %s", res.ServerInfo, ServerName, ServerVersion)
	}
	if len(res.Instructions) < 100 {
		t.Errorf("instructions too short (%d chars); they guide the LLM's tool use", len(res.Instructions))
	}
	for _, want := range []string{"league_standings", "head_to_head", "search_players", "fifa_data.csv"} {
		if !strings.Contains(res.Instructions, want) {
			t.Errorf("instructions missing mention of %q", want)
		}
	}
	if res.Capabilities.Tools == nil {
		t.Error("tools capability not advertised")
	}
	if err := cs.Ping(context.Background(), &mcp.PingParams{}); err != nil {
		t.Errorf("ping failed: %v", err)
	}
}

func TestToolsListed(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	list, err := cs.ListTools(context.Background(), &mcp.ListToolsParams{})
	if err != nil {
		t.Fatalf("ListTools: %v", err)
	}
	names := map[string]*mcp.Tool{}
	for _, tool := range list.Tools {
		names[tool.Name] = tool
	}
	want := []string{
		"dataset_info", "list_competitions", "list_teams", "search_matches",
		"head_to_head", "team_stats", "league_standings", "cup_summary",
		"competition_stats", "compare_seasons", "derby_matches", "list_rivalries",
		"search_players", "player_details", "club_profile",
	}
	for _, name := range want {
		tool, ok := names[name]
		if !ok {
			t.Errorf("tool %q not registered", name)
			continue
		}
		if tool.Description == "" {
			t.Errorf("tool %q has no description", name)
		}
		if tool.InputSchema == nil {
			t.Errorf("tool %q has no input schema", name)
		}
	}
	if len(list.Tools) != len(want) {
		t.Errorf("%d tools registered, want %d", len(list.Tools), len(want))
	}
}

// inputSchemaDocumentsParams verifies the generated JSON schema actually
// describes the typed inputs (descriptions and properties reach the client).
func TestInputSchemasCarryDescriptions(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	list, err := cs.ListTools(context.Background(), &mcp.ListToolsParams{})
	if err != nil {
		t.Fatalf("ListTools: %v", err)
	}
	for _, tool := range list.Tools {
		if tool.Name != "head_to_head" && tool.Name != "team_stats" {
			continue
		}
		raw, err := json.Marshal(tool.InputSchema)
		if err != nil {
			t.Fatalf("marshal schema: %v", err)
		}
		var doc struct {
			Properties map[string]struct {
				Type        string `json:"type"`
				Description string `json:"description"`
			} `json:"properties"`
			Required []string `json:"required"`
		}
		if err := json.Unmarshal(raw, &doc); err != nil {
			t.Fatalf("unmarshal schema: %v", err)
		}
		if _, ok := doc.Properties["team_a"]; tool.Name == "head_to_head" {
			if !ok {
				t.Errorf("head_to_head schema missing team_a property: %s", raw)
			}
		}
		if tool.Name == "team_stats" {
			if _, ok := doc.Properties["team"]; !ok {
				t.Errorf("%s schema missing team property: %s", tool.Name, raw)
			}
		}
		for name, p := range doc.Properties {
			if p.Description == "" {
				t.Errorf("%s.%s has no description in schema", tool.Name, name)
			}
		}
		if tool.Name == "head_to_head" && len(doc.Required) == 0 {
			t.Error("head_to_head schema should require team_a/team_b")
		}
	}
}

func callTool(t *testing.T, cs *mcp.ClientSession, name string, args map[string]any) *mcp.CallToolResult {
	t.Helper()
	res, err := cs.CallTool(context.Background(), &mcp.CallToolParams{Name: name, Arguments: args})
	if err != nil {
		t.Fatalf("CallTool(%s): %v", name, err)
	}
	return res
}

func resultText(t *testing.T, res *mcp.CallToolResult) string {
	t.Helper()
	var b strings.Builder
	for _, c := range res.Content {
		if tc, ok := c.(*mcp.TextContent); ok {
			b.WriteString(tc.Text)
		}
	}
	return b.String()
}

func TestCallStandingsEndToEnd(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := callTool(t, cs, "league_standings", map[string]any{
		"competition": "Brasileirao", "season": "2019",
	})
	if res.IsError {
		t.Fatalf("tool returned error: %s", resultText(t, res))
	}
	text := resultText(t, res)
	for _, want := range []string{"Flamengo", "90 pts", "Champion", "Santos", "Palmeiras"} {
		if !strings.Contains(text, want) {
			t.Errorf("standings text missing %q", want)
		}
	}
	// Structured content must mirror the text.
	if res.StructuredContent == nil {
		t.Fatal("no structured content")
	}
	raw, err := json.Marshal(res.StructuredContent)
	if err != nil {
		t.Fatalf("marshal structured: %v", err)
	}
	var doc struct {
		Rows []struct {
			Team   string `json:"team"`
			Points int    `json:"points"`
		} `json:"rows"`
		Source string `json:"source"`
	}
	if err := json.Unmarshal(raw, &doc); err != nil {
		t.Fatalf("unmarshal structured: %v", err)
	}
	if len(doc.Rows) != 20 || doc.Rows[0].Team != "Flamengo-RJ" || doc.Rows[0].Points != 90 {
		t.Errorf("structured rows = %+v", doc.Rows)
	}
	if doc.Source != "Brasileirao_Matches.csv" {
		t.Errorf("structured source = %q", doc.Source)
	}
}

func TestCallSearchPlayersEndToEnd(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := callTool(t, cs, "search_players", map[string]any{"name": "Neymar"})
	if res.IsError {
		t.Fatalf("tool returned error: %s", resultText(t, res))
	}
	text := resultText(t, res)
	if !strings.Contains(text, "Neymar Jr") || !strings.Contains(text, "92") {
		t.Errorf("player text = %q", text)
	}
}

func TestCallHeadToHeadEndToEnd(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := callTool(t, cs, "head_to_head", map[string]any{
		"team_a": "Flamengo", "team_b": "Fluminense", "limit": 5,
	})
	if res.IsError {
		t.Fatalf("tool returned error: %s", resultText(t, res))
	}
	text := resultText(t, res)
	if !strings.Contains(text, "77") {
		t.Errorf("H2H text should report 77 matches: %q", text)
	}
	if !strings.Contains(text, "showing 5") && !strings.Contains(text, "Showing 5") {
		t.Errorf("H2H text should honour limit=5: %q", text)
	}
}

func TestToolErrorIsReportedAsIsError(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	// A league table for a knockout cup is a tool-level error: the SDK wraps
	// handler errors into an IsError result rather than a protocol failure.
	res := callTool(t, cs, "league_standings", map[string]any{
		"competition": "Copa do Brasil", "season": "2018",
	})
	if !res.IsError {
		t.Errorf("expected IsError result, got: %s", resultText(t, res))
	}
	text := resultText(t, res)
	if !strings.Contains(text, "knockout") && !strings.Contains(text, "cup_summary") {
		t.Errorf("error text unhelpful: %q", text)
	}
}

func TestCallUnknownToolFails(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	_, err := cs.CallTool(context.Background(), &mcp.CallToolParams{
		Name:      "make_me_a_samba",
		Arguments: map[string]any{},
	})
	if err == nil {
		t.Error("calling an unregistered tool should fail at the protocol level")
	}
}

func TestCallCupSummaryEndToEnd(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := callTool(t, cs, "cup_summary", map[string]any{
		"competition": "Libertadores", "season": 2018,
	})
	if res.IsError {
		t.Fatalf("tool returned error: %s", resultText(t, res))
	}
	text := resultText(t, res)
	for _, want := range []string{"group stage", "semifinals", "final", "River Plate", "aggregate 5-3"} {
		if !strings.Contains(text, want) {
			t.Errorf("cup summary missing %q:\n%s", want, text)
		}
	}
}

func TestCallDatasetInfoEndToEnd(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	res := callTool(t, cs, "dataset_info", map[string]any{})
	if res.IsError {
		t.Fatalf("tool returned error: %s", resultText(t, res))
	}
	text := resultText(t, res)
	for _, want := range []string{"23954", "18207", "Brasileirao_Matches.csv", "fifa_data.csv"} {
		if !strings.Contains(text, want) {
			t.Errorf("dataset info missing %q", want)
		}
	}
}

func TestMissingRequiredArgumentIsHandled(t *testing.T) {
	cs, done := newTestServer(t)
	defer done()

	// head_to_head without team names: the SDK rejects the call (schema
	// validation or handler error) — either way it must not panic or hang.
	res, err := cs.CallTool(context.Background(), &mcp.CallToolParams{
		Name:      "head_to_head",
		Arguments: map[string]any{},
	})
	if err == nil && res != nil && !res.IsError {
		t.Errorf("expected an error for missing required args, got: %s", resultText(t, res))
	}
}
