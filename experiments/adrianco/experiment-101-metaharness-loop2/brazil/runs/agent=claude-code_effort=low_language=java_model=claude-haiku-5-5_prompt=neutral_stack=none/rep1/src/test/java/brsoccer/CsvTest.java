package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class CsvTest {

    @Test
    @DisplayName("Given quoted fields with commas and doubled quotes, When parsed, Then values are unwrapped")
    void handlesQuotedFields() {
        List<Map<String, String>> rows = Csv.parse("name,club\n\"Silva, Neymar\",\"Paris \"\"PSG\"\"\"\n");
        assertEquals(1, rows.size());
        assertEquals("Silva, Neymar", rows.get(0).get("name"));
        assertEquals("Paris \"PSG\"", rows.get(0).get("club"));
    }

    @Test
    @DisplayName("Given a UTF-8 byte-order mark and CRLF endings, When parsed, Then headers are clean")
    void handlesBomAndCrlf() {
        List<Map<String, String>> rows = Csv.parse("\uFEFFID,Name\r\n1,São Paulo\r\n2,Grêmio\r\n");
        assertEquals(List.of("1", "2"), rows.stream().map(r -> r.get("ID")).toList());
        assertEquals("Grêmio", rows.get(1).get("Name"));
    }

    @Test
    @DisplayName("Given a field with an embedded newline, When parsed, Then it stays in one cell")
    void handlesEmbeddedNewline() {
        List<Map<String, String>> rows = Csv.parse("a,b\n\"multi\nline\",x\n");
        assertEquals("multi\nline", rows.get(0).get("a"));
        assertEquals("x", rows.get(0).get("b"));
    }

    @Test
    @DisplayName("Given a short row, When parsed, Then missing cells are empty strings")
    void padsShortRows() {
        List<Map<String, String>> rows = Csv.parse("a,b,c\n1,2\n");
        assertEquals("", rows.get(0).get("c"));
    }

    @Test
    @DisplayName("Given an unterminated quote, When parsed, Then the input is rejected")
    void rejectsUnterminatedQuote() {
        assertThrows(IllegalArgumentException.class, () -> Csv.parse("a\n\"open"));
    }
}
