package brsoccer;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * JSON-RPC 2.0 handler for the Model Context Protocol (stdio transport, one message per line).
 * Transport-agnostic: {@link #handle(String)} takes one incoming line and returns the reply line,
 * or null when no reply is due (notifications).
 */
public final class McpServer {

    public static final String PROTOCOL_VERSION = "2024-11-05";
    public static final String SERVER_NAME = "brazilian-soccer-mcp";
    public static final String SERVER_VERSION = "1.0.0";

    private static final int PARSE_ERROR = -32700;
    private static final int INVALID_REQUEST = -32600;
    private static final int METHOD_NOT_FOUND = -32601;
    private static final int INVALID_PARAMS = -32602;

    private final Tools tools;

    public McpServer(Tools tools) {
        this.tools = tools;
    }

    public String handle(String line) {
        Object message;
        try {
            message = Json.parse(line);
        } catch (IllegalArgumentException e) {
            return error(null, PARSE_ERROR, "Parse error: " + e.getMessage());
        }
        if (!(message instanceof Map<?, ?> req) || !(req.get("method") instanceof String method)) {
            return error(null, INVALID_REQUEST, "Invalid Request: expected a JSON-RPC request object");
        }
        boolean isNotification = !req.containsKey("id");
        Object id = req.get("id");
        if (isNotification) {
            // Notifications such as notifications/initialized never receive a reply.
            return null;
        }
        try {
            return response(id, dispatch(method, req.get("params")));
        } catch (RpcException e) {
            return error(id, e.code, e.getMessage());
        }
    }

    private Object dispatch(String method, Object params) {
        Map<?, ?> p = params instanceof Map<?, ?> m ? m : Map.of();
        return switch (method) {
            case "initialize" -> initialize();
            case "ping" -> new LinkedHashMap<String, Object>();
            case "tools/list" -> Map.of("tools", tools.definitions());
            case "tools/call" -> callTool(p);
            default -> throw new RpcException(METHOD_NOT_FOUND, "Method not found: " + method);
        };
    }

    private static Map<String, Object> initialize() {
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("protocolVersion", PROTOCOL_VERSION);
        result.put("capabilities", Map.of("tools", Map.of()));
        result.put("serverInfo", Map.of("name", SERVER_NAME, "version", SERVER_VERSION));
        result.put("instructions", "Query Brazilian football data: matches, team records, standings, "
                + "league statistics and FIFA player ratings.");
        return result;
    }

    private Map<String, Object> callTool(Map<?, ?> p) {
        if (!(p.get("name") instanceof String name) || name.isBlank()) {
            throw new RpcException(INVALID_PARAMS, "tools/call requires a tool 'name'");
        }
        if (!tools.has(name)) {
            throw new RpcException(INVALID_PARAMS, "Unknown tool: " + name);
        }
        Map<String, Object> args = new LinkedHashMap<>();
        if (p.get("arguments") instanceof Map<?, ?> raw) {
            for (Map.Entry<?, ?> e : raw.entrySet()) {
                args.put(String.valueOf(e.getKey()), e.getValue());
            }
        }
        try {
            return toolResult(tools.call(name, args), false);
        } catch (IllegalArgumentException e) {
            return toolResult(e.getMessage(), true);
        }
    }

    private static Map<String, Object> toolResult(String text, boolean isError) {
        Map<String, Object> item = new LinkedHashMap<>();
        item.put("type", "text");
        item.put("text", text);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("content", List.of(item));
        result.put("isError", isError);
        return result;
    }

    private static String response(Object id, Object result) {
        Map<String, Object> msg = new LinkedHashMap<>();
        msg.put("jsonrpc", "2.0");
        msg.put("id", id);
        msg.put("result", result);
        return Json.stringify(msg);
    }

    private static String error(Object id, int code, String message) {
        Map<String, Object> err = new LinkedHashMap<>();
        err.put("code", code);
        err.put("message", message);
        Map<String, Object> msg = new LinkedHashMap<>();
        msg.put("jsonrpc", "2.0");
        msg.put("id", id);
        msg.put("error", err);
        return Json.stringify(msg);
    }

    private static final class RpcException extends RuntimeException {
        private static final long serialVersionUID = 1L;
        private final int code;

        RpcException(int code, String message) {
            super(message);
            this.code = code;
        }
    }
}
