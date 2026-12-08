package brazilsoccer.mcp;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class JsonAndCsvTest {

    @Test
    void Given_json_with_escapes_When_parsed_Then_values_are_decoded() {
        Object v = Json.parse("{\"a\":\"line\\n\\u00e7\\\"q\",\"b\":[1,2.5,true,null]}");
        Map<?, ?> m = (Map<?, ?>) v;
        assertEquals("line\nç\"q", m.get("a"));
        List<?> b = (List<?>) m.get("b");
        assertEquals(4, b.size());
        assertEquals(1L, b.get(0));
        assertEquals(2.5, b.get(1));
        assertEquals(true, b.get(2));
        assertNull(b.get(3));
    }

    @Test
    void Given_malformed_json_When_parsed_Then_it_is_rejected() {
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{\"a\":}"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("[1,2"));
        assertThrows(IllegalArgumentException.class, () -> Json.parse("{} trailing"));
    }

    @Test
    void Given_a_map_with_special_characters_When_written_Then_it_round_trips() {
        Map<String, Object> value = Map.of("text", "São Paulo\t\"q\"\u0001");
        String json = Json.write(value);
        assertEquals(value, Json.parse(json));
        assertTrue(json.contains("\\u0001"));
    }

    @Test
    void Given_quoted_csv_with_embedded_comma_and_newline_When_parsed_Then_fields_are_kept_intact() {
        List<List<String>> rows = Csv.parse("a,b\r\n\"x, y\",\"multi\nline \"\"q\"\"\"\n");
        assertEquals(List.of("a", "b"), rows.get(0));
        assertEquals(List.of("x, y", "multi\nline \"q\""), rows.get(1));
    }

    @Test
    void Given_a_byte_order_mark_When_parsed_Then_the_first_header_is_clean() {
        List<Map<String, String>> records = Csv.withHeader(Csv.parse("﻿id,name\n1,Ana\n"));
        assertEquals("1", records.get(0).get("id"));
        assertFalse(records.get(0).containsKey("﻿id"));
    }

    @Test
    void Given_unterminated_quote_When_parsed_Then_it_fails() {
        assertThrows(IllegalArgumentException.class, () -> Csv.parse("a,\"oops\n"));
    }
}
