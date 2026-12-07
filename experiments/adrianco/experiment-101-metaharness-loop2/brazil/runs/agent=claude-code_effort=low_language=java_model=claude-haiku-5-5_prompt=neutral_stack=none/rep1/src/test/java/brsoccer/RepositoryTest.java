package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.LocalDate;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/** Checks that every provided CSV file is loadable and that overlapping files are not double counted. */
class RepositoryTest {

    private final Repository repo = TestData.repository();

    @Test
    @DisplayName("Given the provided datasets, When loaded, Then all players and matches from every file are present")
    void loadsAllFiles() {
        assertEquals(18207, repo.players().size());
        assertTrue(repo.matches().size() > 15000, "expected all five match files, got " + repo.matches().size());
        Set<Competition> comps = repo.matches().stream().map(Match::competition).collect(Collectors.toSet());
        assertEquals(Set.of(Competition.values()), comps);
    }

    @Test
    @DisplayName("Given Serie A appears in three files, When loaded, Then each season has exactly one copy of each fixture")
    void deduplicatesOverlappingSeasons() {
        long serieA2019 = repo.matches().stream()
                .filter(m -> m.competition() == Competition.BRASILEIRAO && m.season() == 2019).count();
        assertEquals(380, serieA2019);
        Set<String> identities = new HashSet<>();
        for (Match m : repo.matches()) {
            assertTrue(identities.add(m.identity()), "duplicate fixture " + m.identity());
        }
    }

    @Test
    @DisplayName("Given the Copa do Brasil data, When loaded, Then the final of each season is its highest round")
    void flagsCupFinals() {
        Map<Integer, Integer> lastRound = new HashMap<>();
        for (Match m : repo.matches()) {
            // Extended-statistics cup rows carry no round label, so only numbered rounds count.
            if (m.competition() == Competition.COPA_DO_BRASIL && m.round().startsWith("Round ")) {
                lastRound.merge(m.season(), Integer.parseInt(m.round().replace("Round ", "")), Math::max);
            }
        }
        List<Match> finals = repo.matches().stream()
                .filter(m -> m.competition() == Competition.COPA_DO_BRASIL && m.finalMatch()).toList();
        assertFalse(finals.isEmpty());
        for (Match f : finals) {
            assertEquals("Round " + lastRound.get(f.season()), f.round());
        }
        assertTrue(finals.stream().map(Match::season).distinct().count() >= 8, "a final for most seasons");
    }

    @Test
    @DisplayName("Given the Libertadores placeholder rows with NA dates, When loaded, Then they are skipped")
    void skipsUnplayedPlaceholders() {
        // The placeholder row has season "NA"; it would surface as season 0 if it were not skipped.
        assertFalse(repo.matches().stream().anyMatch(m -> m.season() == 0));
        assertTrue(repo.matches().stream().allMatch(m -> m.season() >= 2003));
    }

    @Test
    @DisplayName("Given a Serie A fixture listed with a one-day offset in one file, When loaded, Then it is kept once")
    void keepsOffsetDatesOnce() {
        long flaVsFlu2019 = repo.matches().stream()
                .filter(m -> m.competition() == Competition.BRASILEIRAO && m.season() == 2019
                        && m.involves("flamengo") && m.involves("fluminense")).count();
        assertEquals(2, flaVsFlu2019);
        LocalDate first = repo.matches().stream()
                .filter(m -> m.competition() == Competition.BRASILEIRAO && m.season() == 2019 && m.involves("flamengo"))
                .map(Match::date).min(LocalDate::compareTo).orElseThrow();
        assertEquals(LocalDate.of(2019, 4, 27), first);
    }
}
