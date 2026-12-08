package brazilsoccer.mcp;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * Smoke tests against the real CSV files in data/kaggle. Skipped when the data is absent.
 * Checks that every file loads, overlaps are removed, and the specification's example questions work.
 */
class RealDatasetTest {

    private static final Path DATA = Path.of("data", "kaggle");
    private static SoccerQueries queries;

    @BeforeAll
    static void loadRealData() throws Exception {
        assumeTrue(Files.isRegularFile(DATA.resolve(SoccerData.FILE_FIFA)), "real data not present");
        queries = new SoccerQueries(SoccerData.load(DATA));
    }

    @Test
    void Scenario_All_six_files_are_loadable() {
        SoccerData data = queries.data();
        assertEquals(6, data.matchesPerSource().size() + 1); // five match files + FIFA player file
        assertTrue(data.matchesPerSource().containsKey(SoccerData.FILE_BRASILEIRAO));
        assertTrue(data.matchesPerSource().containsKey(SoccerData.FILE_LIBERTADORES));
        assertTrue(data.players().size() > 18_000, "expected about 18k players, got " + data.players().size());
    }

    @Test
    void Scenario_Brasileirao_2019_has_380_matches_without_duplicates() {
        long n = queries.findMatches(new SoccerQueries.MatchFilter(null, null, SoccerQueries.Venue.ANY, null, null,
                SoccerData.SERIE_A, 2019, null)).size();
        assertEquals(380, n);
    }

    @Test
    void Scenario_Who_won_the_2019_Brasileirao() {
        List<SoccerQueries.StandingRow> table = queries.standings(SoccerData.SERIE_A, 2019);
        assertEquals(20, table.size());
        assertEquals("Flamengo", table.get(0).team().replaceAll("-[A-Z]{2}$", ""));
        assertEquals(90, table.get(0).points());
    }

    @Test
    void Scenario_Flamengo_vs_Fluminense_head_to_head_has_matches() {
        assertTrue(queries.headToHead("Flamengo", "Fluminense", null).matches().size() > 10);
    }

    @Test
    void Scenario_Search_finds_a_player_by_name() {
        List<Player> found = queries.findPlayers(new SoccerQueries.PlayerFilter("Neymar", null, null,
                null, null, null, false), 5);
        assertTrue(found.stream().anyMatch(p -> p.name().equals("Neymar Jr")), found.toString());
    }

    @Test
    void Scenario_Average_goals_per_match_is_plausible() {
        double avg = queries.statistics(SoccerQueries.MatchFilter.any(), 0).averageGoalsPerMatch();
        assertTrue(avg > 1.5 && avg < 4.0, "average goals " + avg);
    }
}
