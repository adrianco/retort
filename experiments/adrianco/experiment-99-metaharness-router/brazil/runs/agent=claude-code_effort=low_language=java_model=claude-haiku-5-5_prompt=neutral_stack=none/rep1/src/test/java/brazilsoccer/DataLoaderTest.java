package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.Optional;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class DataLoaderTest {

    @Test
    @DisplayName("Given the provided data directory, When loaded, Then all six files contribute rows")
    void loadsAllSixFiles() throws IOException {
        // Given the provided Kaggle files
        // When I load the dataset
        Dataset data = DataLoader.load(Path.of("data/kaggle"));
        // Then every source file is loadable and queryable
        assertEquals(6, data.sourceCounts().size());
        data.sourceCounts().forEach((file, n) -> assertTrue(n > 0, file + " should have rows"));
        assertTrue(data.matches().size() > 15000, "de-duplicated matches");
        assertEquals(18207, data.players().size());
        assertTrue(data.brazilianClubs().contains("flamengo"));
    }

    @Test
    @DisplayName("Given dates in ISO and Brazilian formats, When parsed, Then both are understood")
    void parsesDateFormats() {
        assertEquals(Optional.of(LocalDate.of(2023, 9, 24)), DataLoader.parseDate("2023-09-24"));
        assertEquals(Optional.of(LocalDate.of(2012, 5, 19)), DataLoader.parseDate("2012-05-19 18:30:00"));
        assertEquals(Optional.of(LocalDate.of(2003, 3, 29)), DataLoader.parseDate("29/03/2003"));
        assertFalse(DataLoader.parseDate("not a date").isPresent());
    }

    @Test
    @DisplayName("Given goals written as integers, floats or blanks, When parsed, Then only valid pairs are kept")
    void parsesGoals() {
        assertEquals(2, DataLoader.goals("2", "1.0").orElseThrow()[0]);
        assertFalse(DataLoader.goals("", "1").isPresent());
    }

    @Test
    @DisplayName("Given a small league file with a bad row, When loaded, Then the bad row is skipped")
    void skipsBadRows(@TempDir Path dir) throws IOException {
        // Given a file with one valid and one undated row
        Path f = dir.resolve("Brasileirao_Matches.csv");
        Files.writeString(f, "datetime,home_team,home_team_state,away_team,away_team_state,home_goal,away_goal,season,round\n"
                + "2019-05-01 16:00:00,\"Flamengo-RJ\",RJ,\"Santos-SP\",SP,2,1,2019,1\n"
                + ",\"Broken-SP\",SP,\"Row-SP\",SP,0,0,2019,2\n");
        // When loaded
        var rows = DataLoader.loadBrasileirao(f);
        // Then only the valid match remains, with canonical keys
        assertEquals(1, rows.size());
        assertEquals("flamengo", rows.get(0).homeKey());
        assertEquals("Santos", rows.get(0).awayDisplay());
    }

    @Test
    @DisplayName("Given the same match in two sources with different dates, When de-duplicated, Then it is kept once")
    void deduplicatesAcrossSources() {
        Match a = new Match(LocalDate.of(2021, 1, 6), DataLoader.LEAGUE_A, 2021, null,
                "Flamengo", "Fluminense", "flamengo", "fluminense", 1, 2);
        Match b = new Match(LocalDate.of(2021, 1, 7), DataLoader.LEAGUE_A, 2021, null,
                "Flamengo", "Fluminense", "flamengo", "fluminense", 1, 2);
        assertEquals(1, DataLoader.deduplicate(java.util.List.of(a, b)).size());
    }
}
