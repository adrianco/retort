package com.brazil.mcp;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** MCP server over stdio: newline-delimited JSON-RPC 2.0 (MCP initialize / ping / tools/list / tools/call). */
public final class McpServer {
    private final QueryService q;
    private final NaturalLanguage nl;

    public McpServer(QueryService q) { this.q = q; this.nl = new NaturalLanguage(q); }

    public void serve(BufferedReader in, PrintWriter out) {
        String line;
        try {
            while ((line = in.readLine()) != null) {
                if (line.isBlank()) continue;
                String response = handle(line);
                if (response != null) { out.println(response); out.flush(); }
            }
        } catch (IOException e) {
            System.err.println("MCP IO error: " + e.getMessage());
        }
    }

    public String handle(String line) {
        Object parsed;
        try { parsed = Json.parse(line); }
        catch (Exception e) { return error(null, -32700, "Parse error: " + e.getMessage()); }
        Map<String, Object> req = Json.asObject(parsed);
        Object id = req.get("id");
        String method = Json.asString(req.get("method"));
        if (method == null) return error(id, -32600, "Invalid Request: missing method");
        if (id == null && method.startsWith("notifications/")) return null; // notification: no response
        try {
            return switch (method) {
                case "initialize" -> result(id, initialize(req));
                case "ping" -> result(id, Map.of());
                case "tools/list" -> result(id, Map.of("tools", toolDefs()));
                case "tools/call" -> result(id, callTool(req));
                default -> error(id, -32601, "Method not found: " + method);
            };
        } catch (Exception e) {
            return error(id, -32603, e.getMessage());
        }
    }

    private Map<String, Object> initialize(Map<String, Object> req) {
        Map<String, Object> params = Json.asObject(req.get("params"));
        String requested = Json.asString(params.get("protocolVersion"));
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("protocolVersion", requested != null ? requested : "2024-11-05");
        result.put("capabilities", Map.of("tools", Map.of("listChanged", false)));
        result.put("serverInfo", Map.of("name", "brazilian-soccer-mcp", "version", "1.0.0"));
        return result;
    }

    private List<Map<String, Object>> toolDefs() {
        return List.of(
            tool("search_matches", "Search matches by team/opponent, competition, season, and date range.",
                Map.of("type", "object", "properties", Map.of(
                    "team", schema("string", "Team name, e.g. Flamengo"),
                    "opponent", schema("string", "Opponent team name"),
                    "competition", schema("string", "Brasileirão, Copa do Brasil, or Copa Libertadores"),
                    "season", schema("integer", "Season year"),
                    "from_date", schema("string", "ISO date yyyy-MM-dd"),
                    "to_date", schema("string", "ISO date yyyy-MM-dd"),
                    "limit", schema("integer", "Max results")))),
            tool("head_to_head", "Head-to-head record and match list between two teams.",
                Map.of("type", "object", "properties", Map.of(
                    "team_a", schema("string", "First team"), "team_b", schema("string", "Second team"),
                    "competition", schema("string", "Optional competition"), "season", schema("integer", "Optional season")),
                    "required", List.of("team_a", "team_b"))),
            tool("team_statistics", "Wins/draws/losses and goals for a team, optionally by venue.",
                Map.of("type", "object", "properties", Map.of(
                    "team", schema("string", "Team name"), "season", schema("integer", "Optional season"),
                    "competition", schema("string", "Optional competition"),
                    "venue", schema("string", "all, home, or away")),
                    "required", List.of("team"))),
            tool("competition_standings", "League standings calculated from match results for a season.",
                Map.of("type", "object", "properties", Map.of(
                    "season", schema("integer", "Season year"), "competition", schema("string", "Default Brasileirão")),
                    "required", List.of("season"))),
            tool("biggest_wins", "Largest-margin victories, optionally within a competition.",
                Map.of("type", "object", "properties", Map.of(
                    "limit", schema("integer", "Default 10"), "competition", schema("string", "Optional competition")))),
            tool("player_search", "Search FIFA player database by name, nationality, club, position group, or minimum overall.",
                Map.of("type", "object", "properties", Map.of(
                    "name", schema("string", "Name substring"), "nationality", schema("string", "e.g. Brazil"),
                    "club", schema("string", "Club name"), "position", schema("string", "e.g. ST"),
                    "position_group", schema("string", "forwards, midfielders, defenders, goalkeepers"),
                    "min_overall", schema("integer", "Minimum overall rating"), "limit", schema("integer", "Default 20")))),
            tool("top_players", "Highest-rated players, optionally filtered by nationality and/or club.",
                Map.of("type", "object", "properties", Map.of(
                    "nationality", schema("string", "e.g. Brazil"), "club", schema("string", "Club name"),
                    "limit", schema("integer", "Default 10")))),
            tool("aggregate_statistics", "Goals-per-match, win/draw rates for a season/competition.",
                Map.of("type", "object", "properties", Map.of(
                    "season", schema("integer", "Optional season"), "competition", schema("string", "Optional competition")))),
            tool("natural_language_query", "Ask a natural-language question about Brazilian soccer.",
                Map.of("type", "object", "properties", Map.of("question", schema("string", "The question")),
                    "required", List.of("question"))),
            tool("dataset_info", "Report loaded file counts, match/player totals, and competitions.",
                Map.of("type", "object", "properties", Map.of()))
        );
    }

    private static Map<String, Object> schema(String type, String description) {
        Map<String, Object> s = new LinkedHashMap<>();
        s.put("type", type); s.put("description", description);
        return s;
    }

    private static Map<String, Object> tool(String name, String description, Map<String, Object> inputSchema) {
        Map<String, Object> t = new LinkedHashMap<>();
        t.put("name", name); t.put("description", description); t.put("inputSchema", inputSchema);
        return t;
    }

    private Map<String, Object> callTool(Map<String, Object> req) {
        Map<String, Object> params = Json.asObject(req.get("params"));
        String name = Json.asString(params.get("name"));
        Map<String, Object> args = Json.asObject(params.get("arguments"));
        Object text = dispatch(name, args);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("content", List.of(Map.of("type", "text", "text",
            text instanceof String str ? str : Json.stringify(text))));
        result.put("isError", false);
        return result;
    }

    private Object dispatch(String name, Map<String, Object> a) {
        return switch (name == null ? "" : name) {
            case "search_matches" -> {
                var ms = q.searchMatches(Json.asString(a.get("team")), Json.asString(a.get("opponent")),
                    Json.asString(a.get("competition")), Json.asInt(a.get("season")),
                    Dates.parseDate(Json.asString(a.get("from_date"))), Dates.parseDate(Json.asString(a.get("to_date"))),
                    Json.asInt(a.get("limit")) == null ? 50 : Json.asInt(a.get("limit")));
                yield ms.stream().map(Match::describe).toList();
            }
            case "head_to_head" -> {
                if (Json.asString(a.get("team_a")) == null || Json.asString(a.get("team_b")) == null)
                    throw new IllegalArgumentException("team_a and team_b are required");
                yield q.headToHead(Json.asString(a.get("team_a")), Json.asString(a.get("team_b")),
                    Json.asString(a.get("competition")), Json.asInt(a.get("season"))).summary(
                    Json.asString(a.get("team_a")), Json.asString(a.get("team_b")));
            }
            case "team_statistics" -> {
                if (Json.asString(a.get("team")) == null) throw new IllegalArgumentException("team is required");
                yield q.teamStats(Json.asString(a.get("team")), Json.asInt(a.get("season")),
                    Json.asString(a.get("competition")), Json.asString(a.get("venue")) == null ? "all" : Json.asString(a.get("venue")));
            }
            case "competition_standings" -> {
                if (Json.asInt(a.get("season")) == null) throw new IllegalArgumentException("season is required");
                List<QueryService.Standing> st = q.standings(Json.asInt(a.get("season")), Json.asString(a.get("competition")));
                List<String> lines = new ArrayList<>();
                for (int i = 0; i < st.size(); i++) lines.add(st.get(i).format(i + 1));
                yield lines;
            }
            case "biggest_wins" -> q.biggestWins(Json.asInt(a.get("limit")) == null ? 10 : Json.asInt(a.get("limit")),
                    Json.asString(a.get("competition"))).stream().map(Match::describe).toList();
            case "player_search" -> q.searchPlayers(Json.asString(a.get("name")), Json.asString(a.get("nationality")),
                    Json.asString(a.get("club")), Json.asString(a.get("position")), Json.asString(a.get("position_group")),
                    Json.asInt(a.get("min_overall")), Json.asInt(a.get("limit")) == null ? 20 : Json.asInt(a.get("limit")))
                    .stream().map(Player::describe).toList();
            case "top_players" -> q.topRated(Json.asString(a.get("nationality")), Json.asString(a.get("club")),
                    Json.asInt(a.get("limit")) == null ? 10 : Json.asInt(a.get("limit")))
                    .stream().map(Player::describe).toList();
            case "aggregate_statistics" -> q.aggregate(Json.asInt(a.get("season")), Json.asString(a.get("competition")));
            case "natural_language_query" -> {
                if (Json.asString(a.get("question")) == null) throw new IllegalArgumentException("question is required");
                yield nl.answer(Json.asString(a.get("question")));
            }
            case "dataset_info" -> q.datasetInfo();
            default -> throw new IllegalArgumentException("Unknown tool: " + name);
        };
    }

    static String result(Object id, Object result) {
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("jsonrpc", "2.0"); if (id != null) m.put("id", id); m.put("result", result);
        return Json.stringify(m);
    }
    static String error(Object id, int code, String message) {
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("jsonrpc", "2.0"); if (id != null) m.put("id", id);
        m.put("error", Map.of("code", code, "message", message));
        return Json.stringify(m);
    }
}
