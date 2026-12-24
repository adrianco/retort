package com.brazil.mcp;

import org.junit.jupiter.api.*;
import java.nio.file.Path;
import static org.junit.jupiter.api.Assertions.*;

/** Integration test against the real Kaggle CSVs in data/kaggle (run from repo root). */
class RealDataTest {
    static QueryService q;
    @BeforeAll static void load() throws Exception {
        Path dir = Path.of("data/kaggle");
        assertTrue(new DataLoader().hasAllFiles(dir), "all 6 CSV files present");
        q = new QueryService(new DataLoader().load(dir));
    }
    @Test void countsInExpectedRanges() {
        assertTrue(q.data().rawCounts().get("Brasileirao_Matches.csv") >= 4000);
        assertTrue(q.data().rawCounts().get("fifa_data.csv") >= 18000);
        assertTrue(q.data().matches().size() > 15000, "deduped total: " + q.data().matches().size());
        assertTrue(q.data().players().size() > 18000);
    }
    @Test void realHeadToHeadAndStandings() {
        assertFalse(q.headToHead("Flamengo", "Fluminense", null, null).matches().isEmpty());
        var st2019 = q.standings(2019, "Brasileirão");
        assertFalse(st2019.isEmpty());
        assertEquals("Flamengo", st2019.get(0).team()); // 2019 champion, 90 pts
        assertEquals(90, st2019.get(0).points());
    }
    @Test void brazilianPlayersExist() {
        assertFalse(q.topRated("Brazil", null, 5).isEmpty());
        assertTrue(q.searchPlayers("Gabriel Jesus", null, null, null, null, null, 5).size() >= 1);
    }
}
