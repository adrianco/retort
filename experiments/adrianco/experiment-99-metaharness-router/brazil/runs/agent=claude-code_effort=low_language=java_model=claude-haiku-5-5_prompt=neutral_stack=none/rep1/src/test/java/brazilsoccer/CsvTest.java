package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class CsvTest {

    @Test
    @DisplayName("Given quoted fields with commas and escaped quotes, When parsed, Then values are intact")
    void quotedFields() {
        // Given
        String text = "name,note\n\"Doe, John\",\"said \"\"hi\"\"\"\n";

        // When
        List<Map<String, String>> rows = Csv.parse(text);

        // Then
        assertEquals(1, rows.size());
        assertEquals("Doe, John", rows.get(0).get("name"));
        assertEquals("said \"hi\"", rows.get(0).get("note"));
    }

    @Test
    @DisplayName("Given a UTF-8 BOM, CRLF endings and a newline inside quotes, When parsed, Then header is clean")
    void bomCrlfAndEmbeddedNewline() {
        // Given
        String text = "\uFEFFID,Name\r\n1,\"Line one\nLine two\"\r\n2,Grêmio\r\n";

        // When
        List<Map<String, String>> rows = Csv.parse(text);

        // Then
        assertEquals(2, rows.size());
        assertEquals("1", rows.get(0).get("ID"));
        assertEquals("Line one\nLine two", rows.get(0).get("Name"));
        assertEquals("Grêmio", rows.get(1).get("Name"));
    }

    @Test
    @DisplayName("Given a short row, When parsed, Then missing trailing cells are empty strings")
    void shortRowsPadded() {
        List<Map<String, String>> rows = Csv.parse("a,b,c\n1,2\n");
        assertEquals("", rows.get(0).get("c"));
        assertTrue(Csv.parse("").isEmpty());
    }
}
