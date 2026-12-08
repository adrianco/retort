// Package mcp implements a Model Context Protocol server (JSON-RPC 2.0 over
// newline-delimited stdio) exposing the Brazilian soccer knowledge graph to
// LLM clients.
//
// Supported methods:
//
//	initialize, ping, tools/list, tools/call, resources/list, resources/read
//
// Notifications (no id) such as notifications/initialized are accepted and
// produce no response, per the MCP specification. Protocol-level failures
// use JSON-RPC error codes; failures inside a tool invocation are returned
// as a normal result with isError=true so the model can read and react to
// the message.
package mcp

import "encoding/json"

// JSON-R 2.0 error codes used by this server.
const (
	CodeParseError     = -32700
	CodeInvalidRequest = -32600
	CodeMethodNotFound = -32601
	CodeInvalidParams  = -32602
	CodeInternalError  = -32603
)

// Protocol versions this server understands. The newest one is offered when
// the client requests an unknown version.
const (
	ProtocolVersionLatest = "2025-06-18"
)

var supportedProtocols = map[string]bool{
	"2024-11-05": true,
	"2025-03-26": true,
	"2025-06-18": true,
}

// envelope is one JSON-RPC message. ID is a pointer so that "absent"
// (notification) can be distinguished from "present but null".
type envelope struct {
	JSONRPC string           `json:"jsonrpc"`
	ID      *json.RawMessage `json:"id"`
	Method  string           `json:"method"`
	Params  json.RawMessage  `json:"params"`
}

// response is an outgoing JSON-RPC message.
type response struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  any             `json:"result,omitempty"`
	Error   *rpcError       `json:"error,omitempty"`
}

type rpcError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
	Data    any    `json:"data,omitempty"`
}

// ToolDef is one entry of tools/list.
type ToolDef struct {
	Name        string          `json:"name"`
	Description string          `json:"description"`
	InputSchema json.RawMessage `json:"inputSchema"`
}

// toolsListResult is the tools/list payload.
type toolsListResult struct {
	Tools []ToolDef `json:"tools"`
}

// toolCallParams is the tools/call params object.
type toolCallParams struct {
	Name      string         `json:"name"`
	Arguments map[string]any `json:"arguments"`
}

// contentItem is one block of a tool result.
type contentItem struct {
	Type string `json:"type"`
	Text string `json:"text"`
}

// toolCallResult is the tools/call payload.
type toolCallResult struct {
	Content []contentItem `json:"content"`
	IsError bool          `json:"isError,omitempty"`
}

// resourceDef is one entry of resources/list.
type resourceDef struct {
	URI         string `json:"uri"`
	Name        string `json:"name"`
	Description string `json:"description"`
	MimeType    string `json:"mimeType"`
}

type resourcesListResult struct {
	Resources []resourceDef `json:"resources"`
}

type resourceReadParams struct {
	URI string `json:"uri"`
}

type resourceContents struct {
	URI      string `json:"uri"`
	MimeType string `json:"mimeType"`
	Text     string `json:"text"`
}

type resourceReadResult struct {
	Contents []resourceContents `json:"contents"`
}

// initializeResult is the initialize payload.
type initializeResult struct {
	ProtocolVersion string         `json:"protocolVersion"`
	Capabilities    map[string]any `json:"capabilities"`
	ServerInfo      serverInfo     `json:"serverInfo"`
	Instructions    string         `json:"instructions,omitempty"`
}

type serverInfo struct {
	Name    string `json:"name"`
	Version string `json:"version"`
}

func newResponse(id json.RawMessage, result any) *response {
	return &response{JSONRPC: "2.0", ID: id, Result: result}
}

func newError(id json.RawMessage, code int, message string) *response {
	return &response{JSONRPC: "2.0", ID: id, Error: &rpcError{Code: code, Message: message}}
}
