package com.brazil.mcp;

import org.junit.jupiter.api.*;
import java.nio.file.Path;
import static org.junit.jupiter.api.Assertions.*;

class McpServerTest {
    static McpServer server;
    @BeforeAll static void load() throws Exception {
        server = new McpServer(new QueryService(new DataLoader().load(Path.of("src/test/resources/fixtures"))));
    }
    @Test void initializeNegotiatesProtocol() {
        String r = server.handle("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}");
        assertTrue(r.contains("\"protocolVersion\":\"2024-11-05\""));
        assertTrue(r.contains("brazilian-soccer-mcp"));
    }
    @Test void notificationGetsNoResponse() {
        assertNull(server.handle("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}"));
    }
    @Test void toolsListContainsAllTools() {
        String r = server.handle("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}");
        for (String t : new String[]{"search_matches","head_to_head","team_statistics","competition_standings",
            "biggest_wins","player_search","top_players","aggregate_statistics","natural_language_query","dataset_info"})
            assertTrue(r.contains("\"" + t + "\""), t);
    }
    @Test void toolsCallHeadToHead() {
        String r = server.handle("{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"head_to_head\",\"arguments\":{\"team_a\":\"Flamengo\",\"team_b\":\"Fluminense\"}}}");
        assertTrue(r.contains("1 wins")); assertTrue(r.contains("2-1"));
    }
    @Test void toolsCallDatasetInfoAndUnknownMethod() {
        String r = server.handle("{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"dataset_info\",\"arguments\":{}}}");
        Object parsed = Json.parse(r);
        Object text = ((java.util.List<?>) ((java.util.Map<?, ?>) ((java.util.Map<?, ?>) parsed).get("result")).get("content")).get(0);
        assertTrue(((java.util.Map<?, ?>) text).get("text").toString().contains("\"matches\":10"));
        assertTrue(server.handle("{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"nope\"}").contains("-32601"));
    }
}
