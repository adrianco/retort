// Package mcpserver implements a Model Context Protocol (MCP) server for
// the Brazilian soccer knowledge store.
//
// It speaks JSON-RPC 2.0 over stdio following the MCP specification
// (https://modelcontextprotocol.io): messages are framed with
// "Content-Length: N\r\n\r\n" headers (LSP base protocol framing). For
// robustness the reader also accepts bare newline-delimited JSON lines,
// which some simple clients and test harnesses send.
//
// Supported methods: initialize, ping, tools/list, tools/call,
// resources/list, prompts/list, and notifications (ignored). Tool
// execution errors are reported as MCP tool results with isError=true;
// protocol-level problems (unknown method, malformed JSON, unknown tool)
// are reported as JSON-RPC errors.
package mcpserver

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strconv"
	"strings"
	"sync"

	"brazilian-soccer-mcp/store"
)

// ServerInfo identifies this server in the initialize handshake.
const (
	ServerName    = "brazilian-soccer-mcp"
	ServerVersion = "1.0.0"
)

// supportedProtocolVersions are the MCP protocol versions this server
// can speak. The client's requested version is echoed when supported.
var supportedProtocolVersions = map[string]bool{
	"2024-11-05": true,
	"2025-03-26": true,
	"2025-06-18": true,
}

const defaultProtocolVersion = "2024-11-05"

// JSON-RPC error codes.
const (
	codeParseError     = -32700
	codeInvalidRequest = -32600
	codeMethodNotFound = -32601
	codeInvalidParams  = -32602
	codeInternalError  = -32603
)

// Tool is one MCP tool exposure of the store.
type Tool struct {
	Name        string
	Description string
	// InputSchema is a JSON Schema object describing the arguments.
	InputSchema map[string]any
	// Run executes the tool. The returned value is marshalled as JSON
	// into the text content of the tool result. A returned error is
	// reported to the client as isError=true (a tool-level failure),
	// not as a JSON-RPC error.
	Run func(args map[string]any) (any, error)
}

// Server dispatches MCP requests to store tools.
type Server struct {
	store  *store.Store
	tools  []Tool
	byName map[string]*Tool

	mu sync.Mutex // serialises writes to the output stream
}

// New creates a server exposing the given store's tools.
func New(st *store.Store) *Server {
	s := &Server{store: st, byName: map[string]*Tool{}}
	s.tools = defineTools(st)
	for i := range s.tools {
		s.byName[s.tools[i].Name] = &s.tools[i]
	}
	return s
}

// Tools returns the registered tools in declaration order.
func (s *Server) Tools() []Tool { return s.tools }

// rpcRequest is an incoming JSON-RPC 2.0 request or notification.
type rpcRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params,omitempty"`
}

// rpcError is the JSON-RPC error object.
type rpcError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
	Data    any    `json:"data,omitempty"`
}

// rpcResponse is an outgoing JSON-RPC 2.0 response.
type rpcResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  any             `json:"result,omitempty"`
	Error   *rpcError       `json:"error,omitempty"`
}

// HandleMessage processes one raw JSON-RPC message and returns the
// response payload to write, or nil when no response is required
// (notifications, and parse failures that cannot be correlated).
func (s *Server) HandleMessage(payload []byte) []byte {
	var req rpcRequest
	if err := json.Unmarshal(payload, &req); err != nil {
		return marshalResp(&rpcResponse{
			JSONRPC: "2.0",
			ID:      json.RawMessage("null"),
			Error:   &rpcError{Code: codeParseError, Message: "parse error: " + err.Error()},
		})
	}
	if req.JSONRPC != "" && req.JSONRPC != "2.0" {
		// Be lenient; the spec only defines 2.0.
		_ = req.JSONRPC
	}
	if len(req.ID) == 0 || string(req.ID) == "null" {
		// Notification: process side-effect-free methods, never reply.
		s.handleNotification(req.Method, req.Params)
		return nil
	}

	result, rpcErr := s.dispatch(req.Method, req.Params)
	resp := &rpcResponse{JSONRPC: "2.0", ID: req.ID}
	if rpcErr != nil {
		resp.Error = rpcErr
	} else {
		resp.Result = result
	}
	return marshalResp(resp)
}

func marshalResp(resp *rpcResponse) []byte {
	b, err := json.Marshal(resp)
	if err != nil {
		// Should not happen; fall back to a minimal error response.
		b, _ = json.Marshal(&rpcResponse{
			JSONRPC: "2.0",
			ID:      json.RawMessage("null"),
			Error:   &rpcError{Code: codeInternalError, Message: "internal marshal error"},
		})
	}
	return b
}

func (s *Server) handleNotification(method string, params json.RawMessage) {
	// MCP notifications (notifications/initialized, notifications/cancelled,
	// ...): nothing to do for a read-only knowledge server.
	_ = method
	_ = params
}

func (s *Server) dispatch(method string, params json.RawMessage) (any, *rpcError) {
	switch method {
	case "initialize":
		return s.handleInitialize(params), nil
	case "ping":
		return map[string]any{}, nil
	case "tools/list":
		return s.handleToolsList(), nil
	case "tools/call":
		return s.handleToolsCall(params)
	case "resources/list":
		return map[string]any{"resources": []any{}}, nil
	case "prompts/list":
		return map[string]any{"prompts": []any{}}, nil
	case "completion/complete":
		return map[string]any{"completion": map[string]any{"values": []any{}, "hasMore": false}}, nil
	default:
		if strings.HasPrefix(method, "notifications/") {
			return map[string]any{}, nil
		}
		return nil, &rpcError{
			Code:    codeMethodNotFound,
			Message: fmt.Sprintf("method %q not found", method),
		}
	}
}

func (s *Server) handleInitialize(params json.RawMessage) any {
	requested := ""
	if len(params) > 0 {
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		if err := json.Unmarshal(params, &p); err == nil {
			requested = p.ProtocolVersion
		}
	}
	version := defaultProtocolVersion
	if supportedProtocolVersions[requested] {
		version = requested
	}
	return map[string]any{
		"protocolVersion": version,
		"capabilities": map[string]any{
			"tools": map[string]any{"listChanged": false},
		},
		"serverInfo": map[string]any{
			"name":    ServerName,
			"version": ServerVersion,
		},
		"instructions": "Knowledge graph interface for Brazilian soccer: matches (Brasileirão, " +
			"Copa do Brasil, Copa Libertadores, extended stats, 2003-2019 history) and FIFA player " +
			"data. Use list_datasets to discover sources, list_teams/search_players for name " +
			"discovery, and the team/match/standings tools for queries. Team names are normalised " +
			"(accents, state suffixes), so 'Palmeiras', 'Palmeiras-SP' and 'SÃO PAULO'/'Sao Paulo' " +
			"all match. Matches with unplayed/missing scores are returned by search but excluded " +
			"from win/draw/loss statistics.",
	}
}

func (s *Server) handleToolsList() any {
	tools := make([]map[string]any, 0, len(s.tools))
	for _, t := range s.tools {
		tools = append(tools, map[string]any{
			"name":        t.Name,
			"description": t.Description,
			"inputSchema": t.InputSchema,
		})
	}
	return map[string]any{"tools": tools}
}

// toolContent is one text block of a tools/call result.
type toolContent struct {
	Type string `json:"type"`
	Text string `json:"text"`
}

func (s *Server) handleToolsCall(params json.RawMessage) (any, *rpcError) {
	var p struct {
		Name      string         `json:"name"`
		Arguments map[string]any `json:"arguments"`
	}
	if err := json.Unmarshal(params, &p); err != nil {
		return nil, &rpcError{Code: codeInvalidParams, Message: "invalid tools/call params: " + err.Error()}
	}
	if p.Name == "" {
		return nil, &rpcError{Code: codeInvalidParams, Message: "missing tool name"}
	}
	tool, ok := s.byName[p.Name]
	if !ok {
		return nil, &rpcError{
			Code:    codeInvalidParams,
			Message: fmt.Sprintf("unknown tool %q", p.Name),
		}
	}
	if p.Arguments == nil {
		p.Arguments = map[string]any{}
	}

	result, err := tool.Run(p.Arguments)
	if err != nil {
		// Tool-level failure: MCP convention is a result with isError.
		return map[string]any{
			"content": []toolContent{{Type: "text", Text: "Error: " + err.Error()}},
			"isError": true,
		}, nil
	}
	text, merr := marshalJSON(result)
	if merr != nil {
		return nil, &rpcError{Code: codeInternalError, Message: "tool result marshal error: " + merr.Error()}
	}
	return map[string]any{
		"content": []toolContent{{Type: "text", Text: text}},
		"isError": false,
	}, nil
}

func marshalJSON(v any) (string, error) {
	b, err := json.Marshal(v)
	if err != nil {
		return "", err
	}
	return string(b), nil
}

// Serve runs the server loop: read framed (or bare) JSON-RPC messages
// from r, write framed responses to w, until EOF or a read error.
func (s *Server) Serve(r io.Reader, w io.Writer) error {
	br := bufio.NewReader(r)
	for {
		payload, err := readMessage(br)
		if err != nil {
			if errors.Is(err, io.EOF) {
				return nil
			}
			return err
		}
		resp := s.HandleMessage(payload)
		if resp == nil {
			continue // notification
		}
		s.mu.Lock()
		werr := writeFrame(w, resp)
		s.mu.Unlock()
		if werr != nil {
			return werr
		}
	}
}

// readMessage reads one JSON-RPC message. It supports the MCP stdio
// framing ("Content-Length: N" header block followed by the body) and,
// leniently, bare JSON lines.
func readMessage(br *bufio.Reader) ([]byte, error) {
	for {
		line, err := br.ReadString('\n')
		if err != nil && err != io.EOF {
			return nil, err
		}
		trimmed := strings.TrimRight(line, "\r\n")
		if strings.TrimSpace(trimmed) == "" {
			if err == io.EOF {
				return nil, io.EOF
			}
			continue
		}
		if strings.HasPrefix(trimmed, "Content-Length:") {
			n, perr := strconv.Atoi(strings.TrimSpace(trimmed[len("Content-Length:"):]))
			if perr != nil {
				return nil, fmt.Errorf("invalid Content-Length header %q", trimmed)
			}
			// Consume remaining headers up to the blank line.
			for {
				h, herr := br.ReadString('\n')
				if herr != nil && herr != io.EOF {
					return nil, herr
				}
				if strings.TrimSpace(h) == "" {
					break
				}
				if herr == io.EOF {
					return nil, io.ErrUnexpectedEOF
				}
			}
			if n <= 0 {
				return nil, fmt.Errorf("invalid Content-Length %d", n)
			}
			body := make([]byte, n)
			if _, rerr := io.ReadFull(br, body); rerr != nil {
				return nil, rerr
			}
			return body, nil
		}
		// Bare JSON line (lenient mode).
		if err == io.EOF && strings.TrimSpace(trimmed) == "" {
			return nil, io.EOF
		}
		return []byte(trimmed), nil
	}
}

// writeFrame writes a Content-Length framed payload.
func writeFrame(w io.Writer, payload []byte) error {
	header := fmt.Sprintf("Content-Length: %d\r\n\r\n", len(payload))
	if _, err := io.WriteString(w, header); err != nil {
		return err
	}
	_, err := w.Write(payload)
	return err
}
