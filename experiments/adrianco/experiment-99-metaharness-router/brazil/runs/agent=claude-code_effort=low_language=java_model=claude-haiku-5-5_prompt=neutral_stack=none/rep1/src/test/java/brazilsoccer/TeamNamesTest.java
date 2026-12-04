package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class TeamNamesTest {

    @ParameterizedTest(name = "[{index}] \"{0}\" and \"{1}\" are the same club")
    @CsvSource(delimiter = '|', value = {
            "Palmeiras-SP | Palmeiras",
            "Palmeiras SP | Palmeiras",
            "Grêmio | Gremio",
            "Sport Club Corinthians Paulista | Corinthians",
            "Corinthians-SP | Corinthians",
            "EC Bahia | Bahia",
            "Vasco Da Gama RJ | Vasco",
            "Botafogo RJ | Botafogo-RJ",
            "Atlético Mineiro | Atletico-MG",
            "Athletico-PR | Atlético-PR",
            "Atletico Paranaense | Atletico-PR",
            "São Paulo | Sao Paulo",
            "4 de Julho | 4 de Julho EC",
    })
    @DisplayName("Given name variants from different datasets, When keyed, Then they match")
    void variantsShareKey(String a, String b) {
        assertEquals(TeamNames.key(a), TeamNames.key(b));
    }

    @Test
    @DisplayName("Given same-named clubs from different states, When keyed, Then they stay distinct")
    void stateDisambiguatesClubs() {
        assertNotEquals(TeamNames.key("Atlético-MG"), TeamNames.key("Atlético-GO"));
        assertNotEquals(TeamNames.key("Atlético-PR"), TeamNames.key("Atlético-GO"));
    }

    @Test
    @DisplayName("Given a dataset name with a state suffix, When displayed, Then the suffix is removed unless ambiguous")
    void displayNames() {
        assertEquals("Palmeiras", TeamNames.displayName("Palmeiras-SP"));
        assertEquals("Atlético-MG", TeamNames.displayName("Atlético-MG"));
        assertEquals("Boavista Sport Club", TeamNames.displayName(
                "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"));
        assertEquals("Nacional", TeamNames.displayName("Nacional (URU)"));
    }

    @Test
    @DisplayName("Given null input, When keyed, Then an empty key is returned")
    void nullSafe() {
        assertEquals("", TeamNames.key(null));
        assertEquals("", TeamNames.displayName(null));
    }
}
