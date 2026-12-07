// Package mcp implements a Model Context Protocol server (JSON-RPC 2.0 over
// stdio, newline-delimited) exposing Brazilian soccer datasets as tools.
//
// Implemented methods: initialize, notifications/initialized, ping,
// tools/list, tools/call, resources/list, prompts/list. The server follows
// MCP protocol version 2024-11-05 and echoes back newer client protocol
// versions it is compatible with.
package mcp

import (
	"encoding/json"
)

// Protocol metadata.
const (
	// ProtocolVersion is the MCP protocol version this server implements.
	ProtocolVersion = "2024-11-05"
	// ServerName/ServerVersion identify this server in initialize results.
	ServerName    = "brazilian-soccer-mcp"
	ServerVersion = "1.0.0"
)

// SupportedVersions lists client protocol versions this server accepts and
// echoes back (all are tool-compatible).
var SupportedVersions = []string{"2024-11-05", "2025-03-26", "2025-06-18"}

// JSON-RPC 2.0 standard error codes.
const (
	CodeParseError     = -32700
	CodeInvalidRequest = -32600
	CodeMethodNotFound = -32601
	CodeInvalidParams  = -32602
	CodeInternalError  = -32603
)

// RPCRequest is an incoming JSON-RPC 2.0 request or notification.
type RPCRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params,omitempty"`
}

// IsNotification reports whether the request carries no id (notifications
// must not receive a response).
func (r *RPCRequest) IsNotification() bool {
	if len(r.ID) == 0 {
		return true
	}
	trimmed := trimSpace(r.ID)
	return string(trimmed) == "null"
}

// RPCError is a JSON-RPC 2.0 error object.
type RPCError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
	Data    any    `json:"data,omitempty"`
}

// RPCResponse is an outgoing JSON-RPC 2.0 response.
type RPCResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  any             `json:"result,omitempty"`
	Error   *RPCError       `json:"error,omitempty"`
}

// InitializeParams mirrors the MCP initialize request params (only the fields
// this server uses).
type InitializeParams struct {
	ProtocolVersion string `json:"protocolVersion"`
}

// ServerInfo describes the server in initialize results.
type ServerInfo struct {
	Name    string `json:"name"`
	Version string `json:"version"`
}

// InitializeResult mirrors the MCP initialize result.
type InitializeResult struct {
	ProtocolVersion string         `json:"protocolVersion"`
	Capabilities    map[string]any `json:"capabilities"`
	ServerInfo      ServerInfo     `json:"serverInfo"`
	Instructions    string         `json:"instructions,omitempty"`
}

// ToolDef is one entry of tools/list.
type ToolDef struct {
	Name        string         `json:"name"`
	Description string         `json:"description"`
	InputSchema map[string]any `json:"inputSchema"`
}

// ToolListResult is the tools/list result.
type ToolListResult struct {
	Tools []ToolDef `json:"tools"`
}

// CallToolParams mirrors tools/call params.
type CallToolParams struct {
	Name      string         `json:"name"`
	Arguments map[string]any `json:"arguments"`
}

// TextContent is a text content block in a tool result.
type TextContent struct {
	Type string `json:"type"`
	Text string `json:"text"`
}

// CallToolResult mirrors the tools/call result.
type CallToolResult struct {
	Content []TextContent `json:"content"`
	IsError bool          `json:"isError,omitempty"`
}

func trimSpace(b []byte) []byte {
	start := 0
	for start < len(b) && (b[start] == ' ' || b[start] == '\t' || b[start] == '\n' || b[start] == '\r') {
		start++
	}
	end := len(b)
	for end > start && (b[end-1] == ' ' || b[end-1] == '\t' || b[end-1] == '\n' || b[end-1] == '\r') {
		end--
	}
	return b[start:end]
}
