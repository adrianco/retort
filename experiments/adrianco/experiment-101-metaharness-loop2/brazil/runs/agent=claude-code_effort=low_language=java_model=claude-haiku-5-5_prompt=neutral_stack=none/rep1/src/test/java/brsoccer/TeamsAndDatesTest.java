package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.time.LocalDate;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class TeamsAndDatesTest {

    @ParameterizedTest(name = "Given \"{0}\", When normalized, Then key is \"{1}\"")
    @CsvSource(delimiter = '|', value = {
            "Palmeiras-SP|palmeiras",
            "Palmeiras|palmeiras",
            "Sociedade Esportiva Palmeiras|palmeiras",
            "Sport-PE|sport",
            "Sport Club Corinthians Paulista|corinthians",
            "São Paulo|sao paulo",
            "Sao Paulo|sao paulo",
            "Athletico-PR|athletico",
            "Atlético-MG|atletico",
            "Atlético-GO|atletico goianiense",
            "Atletico Goianiense|atletico goianiense",
            "Red Bull Bragantino|bragantino",
            "Atletico Mineiro|atletico",
            "Nacional (URU)|nacional",
            "Barcelona-EQU|barcelona",
            "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ|boavista sport club",
            "Fortaleza FC|fortaleza",
            "EC Bahia|bahia",
            "Vasco Da Gama RJ|vasco",
            "Grêmio|gremio",
            "Avaí-SC|avai"
    })
    @DisplayName("Team name variants resolve to one key")
    void normalizesTeamNames(String raw, String expected) {
        assertEquals(expected, Teams.key(raw));
    }

    @Test
    @DisplayName("Given the same club written with and without state, When keyed, Then keys are equal")
    void variantsShareKey() {
        assertEquals(Teams.key("Flamengo-RJ"), Teams.key("Flamengo"));
        assertEquals(Teams.key("Sao Paulo-SP"), Teams.key("São Paulo"));
    }

    @Test
    @DisplayName("Given a key, When displayed, Then each word is capitalised")
    void displaysKeys() {
        assertEquals("Sao Paulo", Teams.display("sao paulo"));
        assertEquals("Flamengo", Teams.display("flamengo"));
    }

    @ParameterizedTest(name = "Given \"{0}\", When parsed, Then date is {1}")
    @CsvSource({
            "2023-09-24,2023-09-24",
            "2012-05-19 18:30:00,2012-05-19",
            "29/03/2003,2003-03-29",
            "2003.03.29,2003-03-29"
    })
    @DisplayName("Dataset and user date formats are all understood")
    void parsesDateFormats(String raw, String expected) {
        assertEquals(LocalDate.parse(expected), Dates.parse(raw));
    }

    @Test
    @DisplayName("Given an unknown date format, When parsed, Then it is rejected with guidance")
    void rejectsUnknownDate() {
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> Dates.parse("March 3rd"));
        assertEquals(true, e.getMessage().contains("YYYY-MM-DD"));
    }
}
