package mcp

import (
	"bufio"
	"context"
	"encoding/json"
	"io"
	"log"
	"strings"

	"brazilian-soccer-mcp/internal/query"
)

// ServerName and version advertised during initialize.
const (
	ServerName    = "brazilian-soccer-knowledge-graph"
	ServerVersion = "1.0.0"
)

// Server is an MCP server over the Brazilian soccer knowledge graph.
type Server struct {
	Engine *query.Engine
	logger *log.Logger
}

// NewServer builds an MCP server around a query engine.
func NewServer(e *query.Engine) *Server {
	return &Server{Engine: e, logger: log.New(io.Discard, "", 0)}
}

// SetLogger directs server diagnostics to w (use os.Stderr in production;
// stdout must carry only JSON-RPC traffic).
func (s *Server) SetLogger(w io.Writer) {
	s.logger = log.New(w, "[mcp] ", log.LstdFlags)
}

// instructions is the text returned with the initialize result so an LLM
// client knows how to use the server.
func (s *Server) instructions() string {
	var b strings.Builder
	b.WriteString("Knowledge graph of Brazilian soccer built from six Kaggle datasets: ")
	b.WriteString("Brasileirão Série A matches (2003-2022, two source files deduplicated), ")
	b.WriteString("Copa do Brasil (2012-2023), Copa Libertadores (2013-2022), an extended ")
	b.WriteString("2014-2023 match-statistics dataset (Série A/B/C + Copa do Brasil), and a ")
	b.WriteString("FIFA player database (18k players).\n\n")
	b.WriteString("Competition ids: ")
	b.WriteString(competitionIDsForDocs(s.Engine))
	b.WriteString(".\n\n")
	b.WriteString("Key facts:\n")
	b.WriteString("- Team names are normalized across files: \"Palmeiras\", \"Palmeiras-SP\" and \"Palmeiras - SP\" all resolve to the same club; state-qualified names that denote different clubs (Botafogo-RJ vs Botafogo-PB vs Botafogo-SP, Santos-SP vs Santos-AP, Flamengo-RJ vs Flamengo-PI) stay distinct.\n")
	b.WriteString("- Copa do Brasil rounds are numbered 1-8; round \"8\" is the two-legged final. Libertadores uses stages (group stage, round of 16, quarterfinals, semifinals, final).\n")
	b.WriteString("- Standings are calculated from match results (3 points per win); the datasets carry no official title/relegation metadata.\n")
	b.WriteString("- The FIFA player snapshot covers only some Brazilian clubs (e.g. Grêmio, Santos, Cruzeiro, Atlético-MG, Athletico-PR); Flamengo, Palmeiras, São Paulo and Corinthians are absent — tools report this honestly instead of inventing players.\n")
	b.WriteString("- Use list_competitions and list_teams first to discover valid values, then the specific query tools.\n")
	return b.String()
}

// Serve runs the JSON-RPC 2.0 stdio loop until stdin reaches EOF or ctx is
// cancelled. Messages are newline-delimited; each line is one message.
func (s *Server) Serve(ctx context.Context, stdin io.Reader, stdout io.Writer) error {
	scanner := bufio.NewScanner(stdin)
	scanner.Buffer(make([]byte, 0, 64*1024), 16*1024*1024) // tolerate large messages
	enc := json.NewEncoder(stdout)

	for {
		if ctx != nil {
			select {
			case <-ctx.Done():
				return ctx.Err()
			default:
			}
		}
		if !scanner.Scan() {
			if err := scanner.Err(); err != nil && ctx != nil && ctx.Err() != nil {
				return ctx.Err()
			}
			return nil // EOF: client closed the pipe
		}
		line := strings.TrimSpace(scanner.Text())
		if line == "" {
			continue
		}

		resp := s.handleLine(line)
		if resp == nil {
			continue // notification or ignored message
		}
		if err := enc.Encode(resp); err != nil {
			s.logger.Printf("write error: %v", err)
			return err
		}
	}
}

// handleLine processes one JSON-RPC message and returns the response to
// write (nil for notifications).
func (s *Server) handleLine(line string) *response {
	var env envelope
	if err := json.Unmarshal([]byte(line), &env); err != nil {
		return newError(json.RawMessage("null"), CodeParseError, "parse error: "+err.Error())
	}
	if env.JSONRPC != "" && env.JSONRPC != "2.0" {
		return newError(env.IDValue(), CodeInvalidRequest, "invalid JSONRPC version "+env.JSONRPC)
	}
	isNotification := env.ID == nil

	// Batch requests were removed from MCP (2025-03-26); reject politely.
	trimmed := strings.TrimLeft(line, " \t")
	if strings.HasPrefix(trimmed, "[") {
		if isNotification {
			return nil
		}
		return newError(json.RawMessage("null"), CodeInvalidRequest, "batch requests are not supported")
	}

	if env.Method == "" {
		if isNotification {
			return nil
		}
		return newError(env.IDValue(), CodeInvalidRequest, "missing method")
	}

	var result any
	var rpcErr *rpcError

	switch env.Method {
	case "initialize":
		result = s.handleInitialize(env.Params)
	case "ping":
		result = map[string]any{}
	case "tools/list":
		result = toolsListResult{Tools: toolDefs}
	case "tools/call":
		result, rpcErr = s.handleToolsCall(env.Params)
	case "resources/list":
		result = resourcesListResult{Resources: resources}
	case "resources/read":
		result, rpcErr = s.handleResourcesRead(env.Params)
	default:
		if isNotification {
			// Unknown notifications are ignored per JSON-RPC.
			s.logger.Printf("ignoring unknown notification %q", env.Method)
			return nil
		}
		rpcErr = &rpcError{Code: CodeMethodNotFound, Message: "unknown method " + env.Method}
	}

	if isNotification {
		return nil
	}
	if rpcErr != nil {
		return &response{JSONRPC: "2.0", ID: env.IDValue(), Error: rpcErr}
	}
	return &response{JSONRPC: "2.0", ID: env.IDValue(), Result: result}
}

// IDValue returns the request id as raw JSON (or null).
func (e envelope) IDValue() json.RawMessage {
	if e.ID == nil {
		return json.RawMessage("null")
	}
	return *e.ID
}

func (s *Server) handleInitialize(params json.RawMessage) initializeResult {
	version := ProtocolVersionLatest
	if len(params) > 0 {
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		if err := json.Unmarshal(params, &p); err == nil && supportedProtocols[p.ProtocolVersion] {
			version = p.ProtocolVersion
		}
	}
	return initializeResult{
		ProtocolVersion: version,
		Capabilities: map[string]any{
			"tools":     map[string]any{"listChanged": false},
			"resources": map[string]any{"subscribe": false, "listChanged": false},
		},
		ServerInfo:   serverInfo{Name: ServerName, Version: ServerVersion},
		Instructions: s.instructions(),
	}
}

func (s *Server) handleToolsCall(params json.RawMessage) (any, *rpcError) {
	var p toolCallParams
	if len(params) > 0 {
		if err := json.Unmarshal(params, &p); err != nil {
			return nil, &rpcError{Code: CodeInvalidParams, Message: "invalid tools/call params: " + err.Error()}
		}
	}
	if p.Name == "" {
		return nil, &rpcError{Code: CodeInvalidParams, Message: "tools/call requires a tool name"}
	}
	text, isError, err := s.CallTool(p.Name, p.Arguments)
	if err != nil {
		// Unknown tool: protocol-level error.
		return nil, &rpcError{Code: CodeInvalidParams, Message: err.Error()}
	}
	return toolCallResult{
		Content: []contentItem{{Type: "text", Text: text}},
		IsError: isError,
	}, nil
}

func (s *Server) handleResourcesRead(params json.RawMessage) (any, *rpcError) {
	var p resourceReadParams
	if len(params) > 0 {
		if err := json.Unmarshal(params, &p); err != nil {
			return nil, &rpcError{Code: CodeInvalidParams, Message: "invalid resources/read params: " + err.Error()}
		}
	}
	text, err := s.resourceText(p.URI)
	if err != nil {
		return nil, &rpcError{Code: CodeInvalidParams, Message: err.Error()}
	}
	// Find the resource definition for its mime type.
	mime := "text/plain"
	for _, r := range resources {
		if r.URI == p.URI {
			mime = r.MimeType
			break
		}
	}
	return resourceReadResult{
		Contents: []resourceContents{{URI: p.URI, MimeType: mime, Text: text}},
	}, nil
}
