package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class JsonTest {

    @Test
    @DisplayName("Given a JSON-RPC request with nested containers, When parsed, Then structure and types are preserved")
    void parsesNestedStructure() {
        Object v = Json.parse("{\"id\":1,\"params\":{},\"list\":[1,2.5,true,null,\"x\"],\"e\":[]}");
        Map<?, ?> m = (Map<?, ?>) v;
        assertEquals(1L, m.get("id"));
        assertEquals(Map.of(), m.get("params"));
        assertEquals(List.of(), m.get("e"));
        assertEquals(2.5, ((List<?>) m.get("list")).get(1));
        assertNull(((List<?>) m.get("list")).get(3));
    }

    @Test
    @DisplayName("Given escapes and accented text, When round-tripped, Then the text is unchanged")
    void roundTripsEscapesAndUnicode() {
        String original = "Grêmio \"quoted\"\n\tline\\ São Paulo";
        Object parsed = Json.parse(Json.write(Json.obj("s", original)));
        assertEquals(original, ((Map<?, ?>) parsed).get("s"));
    }

    @Test
    @DisplayName("Given a unicode escape, When parsed, Then it decodes to the character")
    void decodesUnicodeEscape() {
        assertEquals("é", Json.parse("\"\\u00e9\""));
    }

    @Test
    @DisplayName("Given malformed input, When parsed, Then an IllegalArgumentException is thrown")
    void rejectsMalformed() {
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{\"a\":"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{} extra"));
    }
}
