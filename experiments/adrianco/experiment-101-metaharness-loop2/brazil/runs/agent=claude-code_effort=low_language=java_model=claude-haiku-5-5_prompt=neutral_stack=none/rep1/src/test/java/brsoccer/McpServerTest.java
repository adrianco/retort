package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/** Exercises the JSON-RPC/MCP layer end to end against the real dataset, without stdio. */
class McpServerTest {

    private McpServer server;

    @BeforeEach
    void setUp() {
        server = new McpServer(new Tools(new QueryService(TestData.repository())));
    }

    private Map<?, ?> rpc(String request) {
        String reply = server.handle(request);
        assertNotNull(reply, "expected a reply to " + request);
        return (Map<?, ?>) Json.parse(reply);
    }

    private static void assertCode(long expected, Map<?, ?> error) {
        assertEquals(expected, ((Number) error.get("code")).longValue());
    }

    private static String text(Map<?, ?> reply) {
        Map<?, ?> result = (Map<?, ?>) reply.get("result");
        List<?> content = (List<?>) result.get("content");
        return (String) ((Map<?, ?>) content.get(0)).get("text");
    }

    @Test
    @DisplayName("Given an initialize request, When handled, Then the server declares tool support and its identity")
    void initializeHandshake() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}");
        Map<?, ?> result = (Map<?, ?>) reply.get("result");
        assertEquals(McpServer.PROTOCOL_VERSION, result.get("protocolVersion"));
        assertTrue(((Map<?, ?>) result.get("capabilities")).containsKey("tools"));
        assertEquals("brazilian-soccer-mcp", ((Map<?, ?>) result.get("serverInfo")).get("name"));
    }

    @Test
    @DisplayName("Given the initialized notification, When handled, Then no reply is sent")
    void notificationsGetNoReply() {
        assertNull(server.handle("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}"));
    }

    @Test
    @DisplayName("Given tools/list, When handled, Then all six tools are advertised with object schemas")
    void listsTools() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}");
        List<?> tools = (List<?>) ((Map<?, ?>) reply.get("result")).get("tools");
        List<String> names = tools.stream().map(t -> (String) ((Map<?, ?>) t).get("name")).toList();
        assertEquals(List.of("search_matches", "team_stats", "head_to_head", "standings", "league_stats", "search_players"),
                names);
        for (Object t : tools) {
            Map<?, ?> schema = (Map<?, ?>) ((Map<?, ?>) t).get("inputSchema");
            assertEquals("object", schema.get("type"));
        }
    }

    @Test
    @DisplayName("Given a standings call, When handled, Then the text reports the 2019 champion")
    void standingsOverMcp() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"standings\",\"arguments\":{\"season\":2019}}}");
        String out = text(reply);
        assertTrue(out.contains("1. Flamengo - 90 pts (28W, 6D, 4L"), out);
        assertEquals(Boolean.FALSE, ((Map<?, ?>) reply.get("result")).get("isError"));
    }

    @Test
    @DisplayName("Given an unknown team, When team_stats is called, Then the tool reports an error with suggestions")
    void unknownTeamIsToolError() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"team_stats\",\"arguments\":{\"team\":\"Palmeirs\"}}}");
        assertEquals(Boolean.TRUE, ((Map<?, ?>) reply.get("result")).get("isError"));
        assertTrue(text(reply).contains("Similar names: Palmeiras"));
    }

    @Test
    @DisplayName("Given a bad argument type, When called, Then the error is reported in the tool result, not as a protocol error")
    void badArgumentIsToolError() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"standings\",\"arguments\":{\"season\":\"nineteen\"}}}");
        assertFalse(reply.containsKey("error"));
        assertEquals(Boolean.TRUE, ((Map<?, ?>) reply.get("result")).get("isError"));
    }

    @Test
    @DisplayName("Given a limit outside 1-100, When called, Then the tool rejects it")
    void limitIsValidated() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"search_matches\",\"arguments\":{\"team\":\"Flamengo\",\"limit\":500}}}");
        assertEquals(Boolean.TRUE, ((Map<?, ?>) reply.get("result")).get("isError"));
    }

    @Test
    @DisplayName("Given an unknown tool name, When called, Then a JSON-RPC invalid-params error is returned")
    void unknownToolIsProtocolError() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{\"name\":\"nope\"}}");
        assertCode(-32602, (Map<?, ?>) reply.get("error"));
    }

    @Test
    @DisplayName("Given an unknown method, When handled, Then method-not-found is returned")
    void unknownMethod() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"resources/list\"}");
        assertCode(-32601, (Map<?, ?>) reply.get("error"));
    }

    @Test
    @DisplayName("Given malformed JSON, When handled, Then a parse error with null id is returned")
    void parseError() {
        Map<?, ?> reply = rpc("{not json");
        assertCode(-32700, (Map<?, ?>) reply.get("error"));
        assertNull(reply.get("id"));
    }

    @Test
    @DisplayName("Given a player search, When handled, Then the reply states the total number of matches")
    void playerSearchReportsTotal() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"search_players\",\"arguments\":{\"name\":\"Neymar\",\"limit\":1}}}");
        String out = text(reply);
        assertTrue(out.matches("(?s)\\d+ players found.*"), out);
        assertTrue(out.contains("1. Neymar Jr - Overall: 92"), out);
    }

    @Test
    @DisplayName("Given a head-to-head call, When handled, Then the text includes the head-to-head summary")
    void headToHeadOverMcp() {
        Map<?, ?> reply = rpc("{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"head_to_head\",\"arguments\":{\"team_a\":\"Flamengo\",\"team_b\":\"Fluminense\",\"limit\":2}}}");
        String out = text(reply);
        assertTrue(out.startsWith("Flamengo vs Fluminense:"), out);
        assertTrue(out.contains("Head-to-head in dataset: Flamengo"), out);
    }
}
