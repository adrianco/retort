package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringReader;
import java.io.StringWriter;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;

/** MCP protocol behaviour, as Given / When / Then scenarios. */
class McpServerTest {

    static McpServer server;

    @BeforeAll
    static void start() throws IOException {
        server = new McpServer(new McpTools(DataLoader.load(Path.of("data/kaggle"))));
    }

    private static Map<?, ?> call(String json) {
        return (Map<?, ?>) Json.parse(server.handle(json));
    }

    private static String text(Map<?, ?> response) {
        Map<?, ?> result = (Map<?, ?>) response.get("result");
        List<?> content = (List<?>) result.get("content");
        return (String) ((Map<?, ?>) content.get(0)).get("text");
    }

    @Nested
    @DisplayName("Feature: Session lifecycle")
    class Lifecycle {

        @Test
        @DisplayName("Scenario: initialize advertises tool support")
        void initialize() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}");
            Map<?, ?> result = (Map<?, ?>) res.get("result");
            assertEquals(McpServer.PROTOCOL_VERSION, result.get("protocolVersion"));
            assertNotNull(((Map<?, ?>) result.get("capabilities")).get("tools"));
            assertEquals(1L, res.get("id"));
        }

        @Test
        @DisplayName("Scenario: client notifications get no response")
        void notificationsAreSilent() {
            assertNull(server.handle("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}"));
        }

        @Test
        @DisplayName("Scenario: unknown methods return a JSON-RPC error")
        void unknownMethod() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"nope\"}");
            assertEquals(-32601L, ((Map<?, ?>) res.get("error")).get("code"));
        }

        @Test
        @DisplayName("Scenario: malformed JSON returns a JSON-RPC error instead of crashing")
        void malformed() {
            Map<?, ?> res = call("{\"jsonrpc\":");
            assertEquals(-32602L, ((Map<?, ?>) res.get("error")).get("code"));
        }
    }

    @Nested
    @DisplayName("Feature: Tool discovery and invocation")
    class Tools {

        @Test
        @DisplayName("Scenario: tools/list exposes every query capability with a schema")
        void listsTools() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}");
            List<?> tools = (List<?>) ((Map<?, ?>) res.get("result")).get("tools");
            List<String> names = tools.stream().map(t -> (String) ((Map<?, ?>) t).get("name")).toList();
            assertTrue(names.containsAll(List.of("search_matches", "team_record", "head_to_head", "standings",
                    "biggest_wins", "goal_stats", "search_players", "brazilian_players_by_club", "dataset_info")));
            tools.forEach(t -> assertNotNull(((Map<?, ?>) t).get("inputSchema")));
        }

        @Test
        @DisplayName("Scenario: head-to-head question returns formatted answer from real data")
        void headToHeadCall() {
            // Given the provided data
            // When a client asks for Flamengo vs Fluminense head-to-head
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":"
                    + "{\"name\":\"head_to_head\",\"arguments\":{\"team\":\"Flamengo\",\"opponent\":\"Fluminense\"}}}");
            // Then the answer is text, not an error
            assertEquals(false, ((Map<?, ?>) res.get("result")).get("isError"));
            assertTrue(text(res).contains("head-to-head"));
        }

        @Test
        @DisplayName("Scenario: standings question answers the 2019 champion")
        void standings() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":"
                    + "{\"name\":\"standings\",\"arguments\":{\"competition\":\"Brasileirão Série A\",\"season\":2019}}}");
            assertTrue(text(res).contains("1. Flamengo - 90 pts (28W, 6D, 4L)"));
        }

        @Test
        @DisplayName("Scenario: bad arguments are reported as tool errors, not protocol errors")
        void badArguments() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":"
                    + "{\"name\":\"standings\",\"arguments\":{\"competition\":\"Brasileirão\"}}}");
            assertEquals(true, ((Map<?, ?>) res.get("result")).get("isError"));
            assertTrue(text(res).contains("season"));
        }

        @Test
        @DisplayName("Scenario: unknown tool name is a protocol error")
        void unknownTool() {
            Map<?, ?> res = call("{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":"
                    + "{\"name\":\"does_not_exist\",\"arguments\":{}}}");
            assertEquals(-32602L, ((Map<?, ?>) res.get("error")).get("code"));
        }

        @Test
        @DisplayName("Scenario: run() serves a whole stdio session line by line")
        void stdioSession() throws IOException {
            String input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\n"
                    + "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n";
            StringWriter sw = new StringWriter();
            server.run(new BufferedReader(new StringReader(input)), new PrintWriter(sw));
            List<String> lines = sw.toString().lines().toList();
            assertEquals(1, lines.size());
            assertFalse(lines.get(0).contains("error"));
        }
    }
}
