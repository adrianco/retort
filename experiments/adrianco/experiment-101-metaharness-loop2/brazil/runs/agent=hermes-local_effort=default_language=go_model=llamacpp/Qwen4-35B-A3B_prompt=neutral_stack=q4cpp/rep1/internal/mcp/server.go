package mcp

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"strings"
	"sync"

	"brazilian-soccer-mcp/internal/store"
)

// Server is an MCP server over stdio. Requests are processed sequentially;
// responses are newline-delimited JSON on the writer.
type Server struct {
	st   *store.Store
	w    io.Writer
	mu   sync.Mutex
	log  io.Writer
	init bool
}

// NewServer creates a server backed by the given store. stdout receives
// JSON-RPC responses; stderr receives diagnostics (never protocol data).
func NewServer(st *store.Store, stdout, stderr io.Writer) *Server {
	return &Server{st: st, w: stdout, log: stderr}
}

// Serve reads JSON-RPC messages line by line until EOF or a read error.
func (s *Server) Serve(stdin io.Reader) error {
	reader := bufio.NewReaderSize(stdin, 1<<20)
	for {
		line, err := reader.ReadBytes('\n')
		if len(bytes.TrimSpace(line)) > 0 {
			s.handleLine(line)
		}
		if err != nil {
			if err == io.EOF {
				return nil
			}
			return err
		}
	}
}

func (s *Server) handleLine(line []byte) {
	trimmed := bytes.TrimSpace(line)
	if len(trimmed) == 0 {
		return
	}
	var req RPCRequest
	if err := json.Unmarshal(trimmed, &req); err != nil {
		s.writeResponse(RPCResponse{
			JSONRPC: "2.0",
			ID:      json.RawMessage("null"),
			Error:   &RPCError{Code: CodeParseError, Message: fmt.Sprintf("parse error: %v", err)},
		})
		return
	}
	if req.Method == "" {
		s.writeResponse(RPCResponse{
			JSONRPC: "2.0",
			ID:      orNull(req.ID),
			Error:   &RPCError{Code: CodeInvalidRequest, Message: "missing method"},
		})
		return
	}
	// Notifications (no id) never receive a response.
	notification := req.IsNotification()

	result, rpcErr := s.dispatch(&req)
	if notification {
		return
	}
	if rpcErr != nil {
		s.writeResponse(RPCResponse{JSONRPC: "2.0", ID: orNull(req.ID), Error: rpcErr})
		return
	}
	s.writeResponse(RPCResponse{JSONRPC: "2.0", ID: orNull(req.ID), Result: result})
}

func orNull(id json.RawMessage) json.RawMessage {
	if len(id) == 0 {
		return json.RawMessage("null")
	}
	return id
}

func (s *Server) writeResponse(resp RPCResponse) {
	s.mu.Lock()
	defer s.mu.Unlock()
	data, err := json.Marshal(resp)
	if err != nil {
		fmt.Fprintf(s.log, "mcp: marshal error: %v\n", err)
		return
	}
	data = append(data, '\n')
	if _, err := s.w.Write(data); err != nil {
		fmt.Fprintf(s.log, "mcp: write error: %v\n", err)
	}
}

// dispatch routes a request and returns (result, rpcError).
func (s *Server) dispatch(req *RPCRequest) (any, *RPCError) {
	switch req.Method {
	case "initialize":
		return s.handleInitialize(req)
	case "notifications/initialized", "initialized", "notifications/cancelled":
		return map[string]any{}, nil
	case "ping":
		return map[string]any{}, nil
	case "tools/list":
		return ToolListResult{Tools: ToolDefs()}, nil
	case "tools/call":
		return s.handleCallTool(req)
	case "resources/list":
		return map[string]any{"resources": []any{}}, nil
	case "resources/templates/list":
		return map[string]any{"resourceTemplates": []any{}}, nil
	case "prompts/list":
		return map[string]any{"prompts": []any{}}, nil
	case "completion/complete":
		return map[string]any{"completion": map[string]any{"values": []string{}, "hasMore": false}}, nil
	default:
		return nil, &RPCError{
			Code:    CodeMethodNotFound,
			Message: fmt.Sprintf("unknown method %q", req.Method),
		}
	}
}

func (s *Server) handleInitialize(req *RPCRequest) (any, *RPCError) {
	version := ProtocolVersion
	if len(req.Params) > 0 {
		var p InitializeParams
		if err := json.Unmarshal(req.Params, &p); err == nil && p.ProtocolVersion != "" {
			for _, supported := range SupportedVersions {
				if p.ProtocolVersion == supported {
					version = supported
					break
				}
			}
		}
	}
	s.init = true
	return InitializeResult{
		ProtocolVersion: version,
		Capabilities: map[string]any{
			"tools":     map[string]any{"listChanged": false},
			"resources": map[string]any{"listChanged": false, "subscribe": false},
			"prompts":   map[string]any{"listChanged": false},
		},
		ServerInfo:   ServerInfo{Name: ServerName, Version: ServerVersion},
		Instructions: serverInstructions(s.st),
	}, nil
}

func (s *Server) handleCallTool(req *RPCRequest) (any, *RPCError) {
	var p CallToolParams
	if len(req.Params) > 0 {
		if err := json.Unmarshal(req.Params, &p); err != nil {
			return nil, &RPCError{Code: CodeInvalidParams, Message: fmt.Sprintf("invalid tools/call params: %v", err)}
		}
	}
	if p.Name == "" {
		return nil, &RPCError{Code: CodeInvalidParams, Message: "tools/call requires a tool name"}
	}
	handler, ok := toolHandlers[p.Name]
	if !ok {
		return nil, &RPCError{
			Code:    CodeInvalidParams,
			Message: fmt.Sprintf("unknown tool %q (available: %s)", p.Name, strings.Join(ToolNames(), ", ")),
		}
	}
	if p.Arguments == nil {
		p.Arguments = map[string]any{}
	}
	text, terr := handler(s.st, p.Arguments)
	if terr != nil {
		// Tool-level failure: report as a result with isError, per MCP.
		return CallToolResult{
			Content: []TextContent{{Type: "text", Text: terr.Message}},
			IsError: true,
		}, nil
	}
	return CallToolResult{
		Content: []TextContent{{Type: "text", Text: text}},
	}, nil
}

// serverInstructions is the human/LLM-readable guidance returned with
// initialize.
func serverInstructions(st *store.Store) string {
	var b strings.Builder
	b.WriteString("Brazilian soccer knowledge graph. Answers natural-language questions about ")
	b.WriteString("players, teams, matches and competitions using pre-loaded Kaggle datasets ")
	b.WriteString("(Brasileirão 2003-2023, Copa do Brasil, Copa Libertadores, Série B/C and the FIFA player database). ")
	b.WriteString("Team names are normalized automatically: \"Palmeiras-SP\", \"Palmeiras\" and full names all resolve to the same club. ")
	if st != nil {
		fmt.Fprintf(&b, "Loaded %d matches and %d players. ", len(st.Matches), len(st.Players()))
	}
	b.WriteString("Use search_matches for fixtures, get_team_record/head_to_head for team stats, ")
	b.WriteString("get_standings for season tables and cup outcomes, search_players for the FIFA database, ")
	b.WriteString("get_team_overview for cross-file team+player views, get_league_summary for aggregates, ")
	b.WriteString("get_derbies for classic rivalries, get_relationships to traverse the knowledge graph, ")
	b.WriteString("and list_competitions for data coverage.")
	return b.String()
}
