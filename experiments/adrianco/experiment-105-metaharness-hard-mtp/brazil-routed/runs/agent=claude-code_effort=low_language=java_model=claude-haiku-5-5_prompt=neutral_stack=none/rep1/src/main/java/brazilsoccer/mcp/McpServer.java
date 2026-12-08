package brazilsoccer.mcp;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintStream;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Model Context Protocol server over newline-delimited JSON-RPC 2.0 (stdio transport).
 * Handles initialize, ping, tools/list and tools/call. Notifications receive no response.
 */
public final class McpServer {

    public static final String PROTOCOL_VERSION = "2024-11-05";
    public static final String SERVER_NAME = "brazilian-soccer-mcp";
    public static final String SERVER_VERSION = "1.0.0";

    static final int PARSE_ERROR = -32700;
    static final int INVALID_REQUEST = -32600;
    static final int METHOD_NOT_FOUND = -32601;
    static final int INVALID_PARAMS = -32602;
    static final int INTERNAL_ERROR = -32603;

    private final Tools tools;

    public McpServer(Tools tools) {
        this.tools = tools;
    }

    /** Reads requests line by line until end of input, writing one response line per request. */
    public void serve(BufferedReader in, PrintStream out) throws IOException {
        String line;
        while ((line = in.readLine()) != null) {
            if (line.isBlank()) {
                continue;
            }
            String response = handle(line);
            if (response != null) {
                out.print(response);
                out.print('\n');
                out.flush();
            }
        }
    }

    /** Handles one JSON-RPC message. Returns the response JSON, or null for notifications. */
    public String handle(String line) {
        Object request;
        try {
            request = Json.parse(line);
        } catch (IllegalArgumentException e) {
            return error(null, PARSE_ERROR, "Parse error: " + e.getMessage());
        }
        if (!(request instanceof Map<?, ?> msg)) {
            return error(null, INVALID_REQUEST, "Request must be a JSON object");
        }
        boolean isNotification = !msg.containsKey("id");
        Object id = msg.get("id");
        if (isNotification) {
            return null; // e.g. notifications/initialized: nothing to answer
        }
        if (!(msg.get("method") instanceof String method)) {
            return error(id, INVALID_REQUEST, "Missing method");
        }
        try {
            return switch (method) {
                case "initialize" -> result(id, initializeResult());
                case "ping" -> result(id, Map.of());
                case "tools/list" -> result(id, Map.of("tools", tools.definitions()));
                case "tools/call" -> toolsCall(id, msg.get("params"));
                default -> error(id, METHOD_NOT_FOUND, "Method not found: " + method);
            };
        } catch (RuntimeException e) {
            System.err.println("Internal error handling " + method + ": " + e);
            return error(id, INTERNAL_ERROR, "Internal error");
        }
    }

    private Map<String, Object> initializeResult() {
        Map<String, Object> info = new LinkedHashMap<>();
        info.put("name", SERVER_NAME);
        info.put("version", SERVER_VERSION);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("protocolVersion", PROTOCOL_VERSION);
        result.put("capabilities", Map.of("tools", Map.of("listChanged", false)));
        result.put("serverInfo", info);
        result.put("instructions", "Answers questions about Brazilian soccer matches (Brasileirão, Copa do Brasil, "
                + "Copa Libertadores), team records and standings, and FIFA player data. "
                + "Team names are matched loosely: 'Flamengo' matches 'Flamengo-RJ'.");
        return result;
    }

    private String toolsCall(Object id, Object params) {
        if (!(params instanceof Map<?, ?> p) || !(p.get("name") instanceof String name)) {
            return error(id, INVALID_PARAMS, "tools/call requires params.name");
        }
        Object argsObj = p.get("arguments");
        if (argsObj != null && !(argsObj instanceof Map<?, ?>)) {
            return error(id, INVALID_PARAMS, "arguments must be an object");
        }
        @SuppressWarnings("unchecked")
        Map<String, Object> args = argsObj == null ? Map.of() : (Map<String, Object>) argsObj;
        if (tools.definitions().stream().noneMatch(d -> name.equals(d.get("name")))) {
            return error(id, INVALID_PARAMS, "Unknown tool: " + name);
        }
        try {
            return result(id, toolResult(tools.call(name, args), false));
        } catch (IllegalArgumentException e) {
            return result(id, toolResult(e.getMessage(), true));
        }
    }

    private static Map<String, Object> toolResult(String text, boolean isError) {
        Map<String, Object> content = new LinkedHashMap<>();
        content.put("type", "text");
        content.put("text", text);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("content", List.of(content));
        result.put("isError", isError);
        return result;
    }

    static String result(Object id, Object result) {
        Map<String, Object> msg = new LinkedHashMap<>();
        msg.put("jsonrpc", "2.0");
        msg.put("id", id);
        msg.put("result", result);
        return Json.write(msg);
    }

    static String error(Object id, int code, String message) {
        Map<String, Object> err = new LinkedHashMap<>();
        err.put("code", code);
        err.put("message", message);
        Map<String, Object> msg = new LinkedHashMap<>();
        msg.put("jsonrpc", "2.0");
        msg.put("id", id);
        msg.put("error", err);
        return Json.write(msg);
    }
}
