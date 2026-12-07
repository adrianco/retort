package com.example.books;

import org.junit.jupiter.api.Test;

import java.util.Map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

class JsonTest {

    @Test
    void parsesFlatObjectWithAllValueTypes() {
        Map<String, Object> m = Json.parseObject(
                " { \"s\" : \"a\\\"b\\u0041\", \"i\": 1999, \"d\": 1.5, \"t\": true, \"f\": false, \"n\": null } ");
        assertEquals("a\"bA", m.get("s"));
        assertEquals(1999L, m.get("i"));
        assertEquals(1.5, m.get("d"));
        assertEquals(Boolean.TRUE, m.get("t"));
        assertEquals(Boolean.FALSE, m.get("f"));
        assertNull(m.get("n"));
        assertTrue(m.containsKey("n"));
    }

    @Test
    void parsesEmptyObject() {
        assertEquals(Map.of(), Json.parseObject("{}"));
    }

    @Test
    void rejectsMalformedInput() {
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject(null));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject(""));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject("[1]"));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject("{\"a\":1"));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject("{\"a\":{}}"));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject("{\"a\":[]}"));
        assertThrows(IllegalArgumentException.class, () -> Json.parseObject("{\"a\":1} x"));
    }

    @Test
    void quotesAndEscapes() {
        assertEquals("\"a\\\"b\\\\c\\n\"", Json.quote("a\"b\\c\n"));
        assertEquals("\"\\u0001\"", Json.quote("\u0001"));
        assertEquals("null", Json.quote(null));
    }
}
