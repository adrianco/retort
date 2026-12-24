package com.brazil.mcp;

import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import java.nio.file.Path;
import java.util.List;
import static org.junit.jupiter.api.Assertions.*;

class QueryServiceTest {
    static QueryService q;
    @BeforeAll static void load() throws Exception {
        q = new QueryService(new DataLoader().load(Path.of("src/test/resources/fixtures")));
    }
    @Test void allFilesLoadAndDedup() {
        assertEquals(6, q.data().rawCounts().size());
        assertEquals(10, q.data().matches().size()); // Sao Paulo 1-1 Flamengo duplicate removed
        assertEquals(5, q.data().players().size());
    }
    @Test void headToHeadFlamengoFluminense() {
        var h = q.headToHead("Flamengo", "Fluminense", null, null);
        assertEquals(2, h.matches().size());
        assertEquals(1, h.aWins()); assertEquals(1, h.bWins()); assertEquals(0, h.draws());
    }
    @Test void teamStatsHome() {
        var s = q.teamStats("Flamengo", 2023, null, "home");
        assertEquals(2, s.matches()); assertEquals(2, s.wins()); assertEquals(0, s.draws());
        assertEquals(4, s.goalsFor()); assertEquals(1, s.goalsAgainst());
    }
    @Test void standings2023Brasileirao() {
        var st = q.standings(2023, "Brasileirão");
        assertFalse(st.isEmpty());
        assertEquals("Flamengo", st.get(0).team());
        assertEquals(4, st.get(0).points());
    }
    @Test void biggestWins() {
        var wins = q.biggestWins(3, null);
        assertEquals("Palmeiras 5-0 Fluminense", wins.get(0).homeTeam() + " " + wins.get(0).homeGoals() + "-" + wins.get(0).awayGoals() + " " + wins.get(0).awayTeam());
    }
    @Test void aggregate() {
        var a = q.aggregate(2023, "Brasileirão");
        assertEquals(3, a.matches()); assertEquals(4, a.totalGoals());
        assertEquals(4.0 / 3.0, a.averageGoalsPerMatch(), 0.001);
    }
    @Test void playersByNameNationalityClubAndGroup() {
        assertEquals(1, q.searchPlayers("Gabriel Barbosa", null, null, null, null, null, 10).size());
        assertEquals(4, q.searchPlayers(null, "Brazil", null, null, null, null, 10).size());
        assertEquals(1, q.searchPlayers(null, null, "Flamengo", null, null, null, 10).size());
        assertEquals(3, q.searchPlayers(null, "Brazil", null, null, "forwards", null, 10).size());
        assertEquals("Neymar Jr", q.topRated("Brazil", null, 1).get(0).name());
    }
    @Test void competitionsForTeam() {
        assertTrue(q.competitionsForTeam("Palmeiras").containsAll(List.of("Brasileirão", "Copa Libertadores")));
    }
    @Test void dateRangeSearch() {
        var ms = q.searchMatches("Flamengo", null, null, null,
            java.time.LocalDate.of(2023, 9, 1), java.time.LocalDate.of(2023, 9, 30), 10);
        assertEquals(3, ms.size()); // 09-03, 09-24 (deduped cup leg), 09-27
    }
}
