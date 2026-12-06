// Package mcp implements a Model Context Protocol server (JSON-RPC 2.0
// over stdio, newline-delimited) exposing Brazilian soccer knowledge-graph
// tools: match search, head-to-head records, team statistics, calculated
// standings, league statistics and player lookup.
//
// Supported methods: initialize, ping, tools/list, tools/call, plus
// notifications/* (ignored). Transport details follow
// https://modelcontextprotocol.io.
package mcp

import (
	"bytes"
	"encoding/json"
	"strings"

	"brazilian-soccer-mcp/internal/query"
)

// ProtocolVersion is the MCP revision this server speaks.
const ProtocolVersion = "2024-11-05"

const (
	serverName    = "brazilian-soccer-mcp"
	serverVersion = "1.0.0"
)

type rpcError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

type rpcRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params"`
}

type rpcResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  any             `json:"result,omitempty"`
	Error   *rpcError       `json:"error,omitempty"`
}

type contentItem struct {
	Type string `json:"type"`
	Text string `json:"text"`
}

type callToolParams struct {
	Name      string         `json:"name"`
	Arguments map[string]any `json:"arguments"`
}

// Server dispatches MCP requests to the query layer.
type Server struct {
	q *query.Querier
}

// New builds an MCP server around a Querier.
func New(q *query.Querier) *Server {
	return &Server{q: q}
}

// HandleMessage processes one newline-delimited JSON-RPC message and
// returns the response line, or nil for notifications and empty input.
func (s *Server) HandleMessage(line []byte) []byte {
	line = bytes.TrimSpace(line)
	if len(line) == 0 {
		return nil
	}
	var req rpcRequest
	if err := json.Unmarshal(line, &req); err != nil {
		return mustJSON(&rpcResponse{
			JSONRPC: "2.0",
			ID:      json.RawMessage("null"),
			Error:   &rpcError{Code: -32700, Message: "parse error"},
		})
	}
	resp := s.dispatch(&req)
	if resp == nil {
		return nil
	}
	return mustJSON(resp)
}

func (s *Server) dispatch(req *rpcRequest) *rpcResponse {
	if req.Method == "" {
		return errorResp(req.ID, -32600, "invalid request")
	}
	// Notifications carry no id; nothing to answer.
	if len(req.ID) == 0 {
		return nil
	}
	switch req.Method {
	case "initialize":
		return okResp(req.ID, map[string]any{
			"protocolVersion": ProtocolVersion,
			"capabilities":    map[string]any{"tools": map[string]any{}},
			"serverInfo":      map[string]any{"name": serverName, "version": serverVersion},
		})
	case "ping":
		return okResp(req.ID, map[string]any{})
	case "tools/list":
		return okResp(req.ID, map[string]any{"tools": ToolDefinitions()})
	case "tools/call":
		return s.handleToolCall(req)
	default:
		if strings.HasPrefix(req.Method, "notifications/") {
			return nil
		}
		return errorResp(req.ID, -32601, "method not found: "+req.Method)
	}
}

func (s *Server) handleToolCall(req *rpcRequest) *rpcResponse {
	var p callToolParams
	if len(req.Params) > 0 {
		if err := json.Unmarshal(req.Params, &p); err != nil {
			return errorResp(req.ID, -32602, "invalid params")
		}
	}
	if p.Name == "" {
		return errorResp(req.ID, -32602, "missing tool name")
	}
	if !ToolExists(p.Name) {
		return errorResp(req.ID, -32602, "unknown tool: "+p.Name)
	}
	result, err := s.callTool(p.Name, p.Arguments)
	if err != nil {
		return okResp(req.ID, map[string]any{
			"content": []contentItem{{Type: "text", Text: "Error: " + err.Error()}},
			"isError": true,
		})
	}
	text, merr := json.MarshalIndent(result, "", "  ")
	if merr != nil {
		return errorResp(req.ID, -32603, "internal error marshalling result")
	}
	return okResp(req.ID, map[string]any{
		"content": []contentItem{{Type: "text", Text: string(text)}},
		"isError": false,
	})
}

func okResp(id json.RawMessage, result any) *rpcResponse {
	return &rpcResponse{JSONRPC: "2.0", ID: id, Result: result}
}

func errorResp(id json.RawMessage, code int, msg string) *rpcResponse {
	return &rpcResponse{JSONRPC: "2.0", ID: id, Error: &rpcError{Code: code, Message: msg}}
}

func mustJSON(v any) []byte {
	b, err := json.Marshal(v)
	if err != nil {
		return []byte(`{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"internal error"}}`)
	}
	return b
}
