package brazilsoccer.mcp;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Scenarios for the MCP JSON-RPC surface, driven through {@link McpServer#handle(String)}. */
class McpServerTest {

    @TempDir
    Path tmp;

    private McpServer server;

    @BeforeEach
    void givenAServerWithLoadedData() throws Exception {
        SoccerQueries queries = new SoccerQueries(SoccerData.load(Fixtures.writeDataset(tmp.resolve("data"))));
        server = new McpServer(new Tools(queries));
    }

    private Map<?, ?> call(String json) {
        String response = server.handle(json);
        assertTrue(response != null, "expected a response");
        return (Map<?, ?>) Json.parse(response);
    }

    private String toolText(Map<?, ?> response) {
        Map<?, ?> result = (Map<?, ?>) response.get("result");
        List<?> content = (List<?>) result.get("content");
        return (String) ((Map<?, ?>) content.get(0)).get("text");
    }

    @Test
    void Scenario_Client_initialises_and_sees_the_tools() {
        // When the client initialises
        Map<?, ?> init = call("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}");
        // Then the server advertises the tools capability and its name
        Map<?, ?> result = (Map<?, ?>) init.get("result");
        assertEquals(McpServer.PROTOCOL_VERSION, result.get("protocolVersion"));
        assertTrue(((Map<?, ?>) result.get("capabilities")).containsKey("tools"));
        assertEquals("brazilian-soccer-mcp", ((Map<?, ?>) result.get("serverInfo")).get("name"));
        // And tools/list returns every tool with a schema
        Map<?, ?> list = call("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}");
        List<?> tools = (List<?>) ((Map<?, ?>) list.get("result")).get("tools");
        assertEquals(9, tools.size());
        for (Object t : tools) {
            assertTrue(((Map<?, ?>) t).get("inputSchema") instanceof Map<?, ?>);
        }
    }

    @Test
    void Scenario_Notifications_get_no_response() {
        assertNull(server.handle("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}"));
    }

    @Test
    void Scenario_Natural_question_answered_by_match_search() {
        // When the client asks for Flamengo vs Fluminense matches
        Map<?, ?> response = call("{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"head_to_head\",\"arguments\":{\"team_a\":\"Flamengo\",\"team_b\":\"Fluminense\"}}}");
        // Then the answer lists each meeting and the head-to-head totals
        String text = toolText(response);
        assertTrue(text.contains("2019-09-03: Flamengo-RJ 2-1 Fluminense-RJ"), text);
        assertTrue(text.contains("Head-to-head in dataset: Flamengo 1 wins, Fluminense 1 wins, 0 draws"), text);
        assertEquals(Boolean.FALSE, ((Map<?, ?>) response.get("result")).get("isError"));
    }

    @Test
    void Scenario_Standings_answer_names_the_champion() {
        Map<?, ?> response = call("{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"standings\",\"arguments\":{\"season\":2019}}}");
        String text = toolText(response);
        assertTrue(text.contains("1. Flamengo-RJ - 7 pts (2W, 1D, 1L)"), text);
        assertTrue(text.contains("Champion"), text);
    }

    @Test
    void Scenario_Invalid_input_is_reported_as_a_tool_error_not_a_crash() {
        Map<?, ?> response = call("{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"standings\",\"arguments\":{\"season\":\"2019\"}}}");
        Map<?, ?> result = (Map<?, ?>) response.get("result");
        assertEquals(Boolean.TRUE, result.get("isError"));
        assertTrue(toolText(response).contains("season must be an integer"));
    }

    @Test
    void Scenario_Bad_date_and_venue_are_rejected() {
        Map<?, ?> badDate = call("{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"search_matches\",\"arguments\":{\"team\":\"Flamengo\",\"date_from\":\"yesterday\"}}}");
        assertEquals(Boolean.TRUE, ((Map<?, ?>) badDate.get("result")).get("isError"));
        Map<?, ?> badVenue = call("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"team_record\",\"arguments\":{\"team\":\"Flamengo\",\"venue\":\"north\"}}}");
        assertEquals(Boolean.TRUE, ((Map<?, ?>) badVenue.get("result")).get("isError"));
    }

    @Test
    void Scenario_Unknown_method_and_tool_return_protocol_errors() {
        Map<?, ?> unknownMethod = call("{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"resources/list\"}");
        assertEquals(-32601L, ((Map<?, ?>) unknownMethod.get("error")).get("code"));
        Map<?, ?> unknownTool = call("{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"drop_tables\"}}");
        assertEquals(-32602L, ((Map<?, ?>) unknownTool.get("error")).get("code"));
    }

    @Test
    void Scenario_Malformed_json_gets_a_parse_error_with_null_id() {
        Map<?, ?> response = (Map<?, ?>) Json.parse(server.handle("{not json"));
        assertEquals(-32700L, ((Map<?, ?>) response.get("error")).get("code"));
        assertNull(response.get("id"));
    }

    @Test
    void Scenario_Player_query_returns_ranked_players() {
        Map<?, ?> response = call("{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"tools/call\",\"params\":"
                + "{\"name\":\"search_players\",\"arguments\":{\"nationality\":\"Brazil\",\"limit\":2}}}");
        String text = toolText(response);
        assertTrue(text.startsWith("Players found"), text);
        assertTrue(text.contains("1. Alisson - Overall: 89"), text);
        assertTrue(text.contains("2. Fabinho - Overall: 86"), text);
    }
}
