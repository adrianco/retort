package brazilsoccer;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.List;
import java.util.Map;

/**
 * Model Context Protocol server over newline-delimited JSON-RPC 2.0 (stdio transport).
 * Supports initialize, ping, tools/list and tools/call.
 */
public final class McpServer {

    public static final String PROTOCOL_VERSION = "2024-11-05";
    static final String SERVER_NAME = "brazilian-soccer-mcp";
    static final String SERVER_VERSION = "1.0.0";

    private final McpTools tools;

    public McpServer(McpTools tools) {
        this.tools = tools;
    }

    /** Serves requests until the input closes. */
    public void run(BufferedReader in, PrintWriter out) throws IOException {
        String line;
        while ((line = in.readLine()) != null) {
            if (line.isBlank()) continue;
            String response = handle(line);
            if (response != null) {
                out.println(response);
                out.flush();
            }
        }
    }

    /**
     * Handles one JSON-RPC message.
     *
     * @return the serialized response, or {@code null} for notifications
     */
    public String handle(String message) {
        Object id = null;
        try {
            Object parsed = Json.parse(message);
            if (!(parsed instanceof Map<?, ?> req)) {
                return error(null, -32600, "Invalid Request: expected an object");
            }
            id = req.get("id");
            boolean isNotification = !req.containsKey("id");
            String method = req.get("method") instanceof String s ? s : null;
            if (method == null) {
                return error(id, -32600, "Invalid Request: missing method");
            }
            Object params = req.get("params");
            Map<String, Object> p = params instanceof Map<?, ?> pm ? castMap(pm) : Map.of();

            Object result = switch (method) {
                case "initialize" -> initialize();
                case "ping" -> Map.of();
                case "tools/list" -> Json.obj("tools", tools.descriptors());
                case "tools/call" -> callTool(p);
                default -> null;
            };
            if (isNotification) {
                return null; // e.g. notifications/initialized: no response
            }
            if (result == null && !isKnown(method)) {
                return error(id, -32601, "Method not found: " + method);
            }
            return success(id, result);
        } catch (IllegalArgumentException e) {
            return error(id, -32602, e.getMessage());
        }
    }

    private static boolean isKnown(String method) {
        return List.of("initialize", "ping", "tools/list", "tools/call").contains(method);
    }

    private static Map<String, Object> initialize() {
        return Json.obj(
                "protocolVersion", PROTOCOL_VERSION,
                "capabilities", Json.obj("tools", Json.obj()),
                "serverInfo", Json.obj("name", SERVER_NAME, "version", SERVER_VERSION));
    }

    private Map<String, Object> callTool(Map<String, Object> params) {
        Object nameObj = params.get("name");
        if (!(nameObj instanceof String name)) {
            throw new IllegalArgumentException("tools/call requires a 'name' string");
        }
        Map<String, Object> args = params.get("arguments") instanceof Map<?, ?> am ? castMap(am) : Map.of();
        try {
            String text = tools.call(name, args);
            return Json.obj("content", List.of(Json.obj("type", "text", "text", text)), "isError", false);
        } catch (IllegalArgumentException e) {
            if (e.getMessage() != null && e.getMessage().startsWith("Unknown tool")) {
                throw e;
            }
            return Json.obj("content", List.of(Json.obj("type", "text", "text", "Error: " + e.getMessage())),
                    "isError", true);
        }
    }

    private static String success(Object id, Object result) {
        return Json.write(Json.obj("jsonrpc", "2.0", "id", id, "result", result));
    }

    private static String error(Object id, int code, String message) {
        return Json.write(Json.obj("jsonrpc", "2.0", "id", id,
                "error", Json.obj("code", code, "message", message)));
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> castMap(Map<?, ?> m) {
        return (Map<String, Object>) m;
    }
}
