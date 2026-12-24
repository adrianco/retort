package com.brazil.mcp;

import org.junit.jupiter.api.Test;
import static org.junit.jupiter.api.Assertions.*;

class NormalizationTest {
    @Test void stateSuffixStripped() {
        assertEquals("Palmeiras", TeamNormalizer.display("Palmeiras-SP"));
        assertEquals("América", TeamNormalizer.display("América - MG"));
        assertEquals("Palmeiras", TeamNormalizer.display("Palmeiras - SP"));
    }
    @Test void accentsAndParentheses() {
        assertEquals("Nacional", TeamNormalizer.display("Nacional (URU)"));
        assertTrue(TeamNormalizer.matches("Grêmio", "gremio"));
        assertTrue(TeamNormalizer.matches("São Paulo", "sao paulo"));
        assertTrue(TeamNormalizer.matches("América - MG", "America"));
        assertFalse(TeamNormalizer.matches("Flamengo-RJ", "Palmeiras"));
    }
    @Test void longNamesAliased() {
        assertTrue(TeamNormalizer.matches("Sport Club Corinthians Paulista", "Corinthians"));
        assertTrue(TeamNormalizer.matches("Corinthians", "Sport Club Corinthians Paulista"));
    }
    @Test void datesInAllFormats() {
        assertEquals("2023-09-24", Dates.format(Dates.parseDate("2023-09-24")));
        assertEquals("2012-05-19", Dates.format(Dates.parseDate("2012-05-19 18:30:00")));
        assertEquals("2003-03-29", Dates.format(Dates.parseDate("29/03/2003")));
        assertNull(Dates.parseDate("not a date"));
    }
    @Test void jsonRoundTrip() {
        Object v = Json.parse("{\"a\":[1,2.5,\"x\\n\",true,null],\"b\":{\"c\":\"São Paulo\"}}");
        assertEquals("{\"a\":[1,2.5,\"x\\n\",true,null],\"b\":{\"c\":\"São Paulo\"}}", Json.stringify(v));
    }
}
