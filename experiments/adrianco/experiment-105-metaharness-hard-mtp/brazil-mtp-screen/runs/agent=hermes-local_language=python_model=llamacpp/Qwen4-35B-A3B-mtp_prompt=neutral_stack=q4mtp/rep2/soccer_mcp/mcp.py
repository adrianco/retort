"""Minimal MCP (Model Context Protocol) server implementation.

Implements the parts of the protocol this server needs, over stdio with
newline-delimited JSON-RPC 2.0 messages (the transport MCP specifies for
local servers):

* ``initialize`` / ``notifications/initialized`` handshake
* ``ping``
* ``tools/list`` and ``tools/call``
* ``resources/list`` and ``resources/read``
* JSON batches (arrays of requests) and notifications (no ``id`` -> no response)

No third-party dependencies: the official ``mcp`` Python SDK is not
required to run or test this server.

Reference: https://modelcontextprotocol.io
"""

from __future__ import annotations

import json
import sys
from typing import Callable, Dict, Iterable, List, Optional, TextIO, Union

PROTOCOL_VERSION = "2024-11-05"
SUPPORTED_PROTOCOL_VERSIONS = {"2024-11-05", "2025-03-26", "2025-06-18"}

# JSON-RPC error codes
PARSE_ERROR = -32700
INVALID_REQUEST = -32600
METHOD_NOT_FOUND = -32601
INVALID_PARAMS = -32602
INTERNAL_ERROR = -32603


class ToolError(Exception):
    """Raised by tool handlers for expected failures (bad args, no results).

    Surfaced to the client as a normal ``tools/call`` result with
    ``isError: true`` instead of a protocol-level error.
    """


class ResourceError(Exception):
    """Raised for unknown/unreadable resources."""


Handler = Callable[[dict], Union[str, dict]]


class ToolSpec:
    def __init__(self, name: str, description: str, input_schema: dict, handler: Handler):
        self.name = name
        self.description = description
        self.input_schema = input_schema
        self.handler = handler

    def listing(self) -> dict:
        return {
            "name": self.name,
            "description": self.description,
            "inputSchema": self.input_schema,
        }


class ResourceSpec:
    def __init__(self, uri: str, name: str, description: str, mime_type: str,
                 reader: Callable[[], str]):
        self.uri = uri
        self.name = name
        self.description = description
        self.mime_type = mime_type
        self._reader = reader

    def listing(self) -> dict:
        return {
            "uri": self.uri,
            "name": self.name,
            "description": self.description,
            "mimeType": self.mime_type,
        }


class MCPServer:
    def __init__(self, name: str, version: str):
        self.name = name
        self.version = version
        self.tools: Dict[str, ToolSpec] = {}
        self.resources: Dict[str, ResourceSpec] = {}
        self._client_info: dict = {}

    # ------------------------------------------------------------- registration

    def add_tool(self, name: str, description: str, input_schema: dict, handler: Handler) -> None:
        self.tools[name] = ToolSpec(name, description, input_schema, handler)

    def add_resource(self, uri: str, name: str, description: str, mime_type: str,
                     reader: Callable[[], str]) -> None:
        self.resources[uri] = ResourceSpec(uri, name, description, mime_type, reader)

    # ------------------------------------------------------------- dispatch

    def handle_message(self, message) -> Union[dict, List[dict], None]:
        """Handle one decoded JSON-RPC message; None means "no response"."""
        if isinstance(message, list):  # JSON-RPC batch
            responses = [self._handle_one(m) for m in message]
            responses = [r for r in responses if r is not None]
            return responses if responses else None
        return self._handle_one(message)

    def _handle_one(self, message) -> Optional[dict]:
        if not isinstance(message, dict):
            return _error(None, INVALID_REQUEST, "Request must be a JSON object.")
        if message.get("jsonrpc") != "2.0":
            return _error(message.get("id"), INVALID_REQUEST,
                          "Only JSON-RPC 2.0 messages are supported.")
        method = message.get("method")
        params = message.get("params") or {}
        is_request = "id" in message
        if not isinstance(method, str):
            return _error(message.get("id"), INVALID_REQUEST, "Missing method.") if is_request else None

        try:
            result = self._dispatch(method, params if isinstance(params, dict) else {})
        except _ProtocolError as exc:
            return _error(message.get("id"), exc.code, exc.message) if is_request else None
        except Exception as exc:  # pragma: no cover - defensive
            return _error(message.get("id"), INTERNAL_ERROR, f"Internal error: {exc}") \
                if is_request else None

        if not is_request:
            return None  # notification: never respond
        return {"jsonrpc": "2.0", "id": message["id"], "result": result}

    def _dispatch(self, method: str, params: dict):
        if method == "initialize":
            return self._initialize(params)
        if method.startswith("notifications/"):
            if method == "notifications/initialized":
                return {}
            return {}
        if method == "ping":
            return {}
        if method == "tools/list":
            return {"tools": [tool.listing() for tool in self.tools.values()]}
        if method == "tools/call":
            return self._tool_call(params)
        if method == "resources/list":
            return {"resources": [res.listing() for res in self.resources.values()]}
        if method == "resources/read":
            return self._resource_read(params)
        raise _ProtocolError(METHOD_NOT_FOUND, f"Unknown method: {method}")

    def _initialize(self, params: dict) -> dict:
        self._client_info = params.get("clientInfo") or {}
        requested = params.get("protocolVersion")
        version = requested if requested in SUPPORTED_PROTOCOL_VERSIONS else PROTOCOL_VERSION
        return {
            "protocolVersion": version,
            "capabilities": {
                "tools": {"listChanged": False},
                "resources": {"subscribe": False, "listChanged": False},
            },
            "serverInfo": {"name": self.name, "version": self.version},
            "instructions": (
                "Brazilian soccer knowledge base. Use search_matches, head_to_head, "
                "team_stats, standings, league_stats and biggest_wins for match data; "
                "search_players, player_details and club_report for player data; "
                "graph_query/graph_summary for the relationship graph. Team names in "
                "any dataset variant (e.g. 'Palmeiras-SP') are normalized automatically."
            ),
        }

    def _tool_call(self, params: dict) -> dict:
        name = params.get("name")
        arguments = params.get("arguments") or {}
        if not isinstance(name, str) or name not in self.tools:
            raise _ProtocolError(INVALID_PARAMS, f"Unknown tool: {name!r}")
        if not isinstance(arguments, dict):
            raise _ProtocolError(INVALID_PARAMS, "'arguments' must be an object.")
        tool = self.tools[name]
        try:
            output = tool.handler(arguments)
        except ToolError as exc:
            return {"content": [{"type": "text", "text": f"Error: {exc}"}], "isError": True}
        except ValueError as exc:
            return {"content": [{"type": "text", "text": f"Error: {exc}"}], "isError": True}
        if isinstance(output, dict):
            text = json.dumps(output, indent=2, ensure_ascii=False, default=str)
            result = {
                "content": [{"type": "text", "text": text}],
                "structuredContent": output,
            }
        else:
            result = {"content": [{"type": "text", "text": str(output)}]}
        return result

    def _resource_read(self, params: dict) -> dict:
        uri = params.get("uri")
        if uri not in self.resources:
            raise _ProtocolError(INVALID_PARAMS, f"Unknown resource: {uri!r}")
        try:
            text = self.resources[uri]._reader()
        except ResourceError as exc:
            raise _ProtocolError(INTERNAL_ERROR, str(exc))
        return {"contents": [{"uri": uri, "mimeType": self.resources[uri].mime_type,
                              "text": text}]}

    # ------------------------------------------------------------- stdio loop

    def serve_stdio(self, stdin: Optional[TextIO] = None, stdout: Optional[TextIO] = None) -> None:
        """Read newline-delimited JSON-RPC from stdin, write responses to stdout."""
        inp: TextIO = stdin if stdin is not None else sys.stdin
        out: TextIO = stdout if stdout is not None else sys.stdout
        for line in inp:
            line = line.strip()
            if not line:
                continue
            try:
                message = json.loads(line)
            except json.JSONDecodeError:
                response = _error(None, PARSE_ERROR, "Parse error: invalid JSON.")
            else:
                response = self.handle_message(message)
            if response is not None:
                out.write(json.dumps(response, ensure_ascii=False, default=str) + "\n")
                out.flush()


class _ProtocolError(Exception):
    def __init__(self, code: int, message: str):
        super().__init__(message)
        self.code = code
        self.message = message


def _error(request_id, code: int, message: str) -> dict:
    return {
        "jsonrpc": "2.0",
        "id": request_id,
        "error": {"code": code, "message": message},
    }