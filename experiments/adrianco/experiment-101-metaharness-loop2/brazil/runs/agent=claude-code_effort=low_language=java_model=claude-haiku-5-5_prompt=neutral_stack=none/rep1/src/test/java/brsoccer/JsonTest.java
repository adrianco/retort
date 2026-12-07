package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class JsonTest {

    @Test
    @DisplayName("Given a JSON-RPC request, When parsed, Then fields and types are preserved")
    void parsesNestedDocument() {
        Object doc = Json.parse("{\"jsonrpc\":\"2.0\",\"id\":7,\"params\":{\"ok\":true,\"list\":[1,2.5,null]}}");
        Map<?, ?> map = assertInstanceOf(Map.class, doc);
        assertEquals("2.0", map.get("jsonrpc"));
        assertEquals(7L, map.get("id"));
        Map<?, ?> params = assertInstanceOf(Map.class, map.get("params"));
        assertEquals(Boolean.TRUE, params.get("ok"));
        assertEquals(List.of(1L, 2.5, "null-placeholder").size(), ((List<?>) params.get("list")).size());
        assertNull(((List<?>) params.get("list")).get(2));
    }

    @Test
    @DisplayName("Given escaped text and unicode, When parsed, Then characters decode correctly")
    void decodesEscapesAndUnicode() {
        assertEquals("São Paulo\n\"Grêmio\"\t\\/", Json.parse("\"São Paulo\\n\\\"Grêmio\\\"\\t\\\\\\/\""));
        assertEquals("é", Json.parse("\"\\u00e9\""));
    }

    @Test
    @DisplayName("Given malformed input, When parsed, Then an IllegalArgumentException describes the problem")
    void rejectsMalformedInput() {
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{\"a\":"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{\"a\" 1}"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("[1,2] extra"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("\"unterminated"));
    }

    @Test
    @DisplayName("Given a map with special characters, When stringified and re-parsed, Then it round-trips")
    void roundTrips() {
        Map<String, Object> original = Map.of("text", "line1\nline2 \"quoted\" ção", "n", 42L, "flag", false);
        String json = Json.stringify(original);
        assertFalse(json.contains("\n"), "control characters must be escaped");
        assertEquals(original, Json.parse(json));
    }

    @Test
    @DisplayName("Given a non-finite double, When stringified, Then it is written as null")
    void nonFiniteNumbersBecomeNull() {
        assertEquals("[null]", Json.stringify(List.of(Double.NaN)));
        assertTrue(Json.stringify(List.of(1.5)).contains("1.5"));
    }
}
