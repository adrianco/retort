package brazilsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;

/** Behaviour of the query service, written as Given / When / Then scenarios. */
class QueriesTest {

    static final String LEAGUE = "Brasileirão Série A";

    /** Small hand-made dataset so every expected value is obvious. */
    static Queries fixture() {
        List<Match> ms = List.of(
                match("2023-05-01", LEAGUE, 2023, "Flamengo-RJ", "Fluminense-RJ", 2, 1),
                match("2023-06-01", LEAGUE, 2023, "Fluminense-RJ", "Flamengo-RJ", 0, 0),
                match("2023-07-01", LEAGUE, 2023, "Palmeiras-SP", "Flamengo-RJ", 3, 0),
                match("2023-08-01", LEAGUE, 2023, "Flamengo", "Palmeiras", 1, 1),
                match("2022-05-01", "Copa do Brasil", 2022, "Palmeiras", "Flamengo", 0, 2));
        List<Player> ps = List.of(
                new Player(1, "Gabriel Barbosa", 27, "Brazil", 85, 85, "Flamengo", "ST", Optional.of(9)),
                new Player(2, "Ronaldo Nazário", 30, "Brazil", 90, 90, "Real Madrid", "ST", Optional.empty()),
                new Player(3, "Pedro Silva", 22, "Brazil", 70, 80, "Flamengo", "CM", Optional.empty()),
                new Player(4, "Lionel Messi", 31, "Argentina", 94, 94, "FC Barcelona", "RW", Optional.of(10)));
        return new Queries(new Dataset(ms, ps, Set.of("flamengo", "fluminense", "palmeiras"), Map.of()));
    }

    static Match match(String date, String comp, int season, String home, String away, int hg, int ag) {
        return new Match(LocalDate.parse(date), comp, season, null,
                TeamNames.displayName(home), TeamNames.displayName(away),
                TeamNames.key(home), TeamNames.key(away), hg, ag);
    }

    @Nested
    @DisplayName("Feature: Match queries")
    class MatchQueries {

        @Test
        @DisplayName("Scenario: find matches between two teams, newest first")
        void headToHeadList() {
            // Given the fixture dataset
            Queries q = fixture();
            // When I search for matches between "Flamengo" and "Fluminense"
            List<Match> found = q.findMatches("Flamengo", "Fluminense", null, null, null, null);
            // Then I receive both matches, newest first, with date, scores and competition
            assertEquals(2, found.size());
            assertEquals(LocalDate.parse("2023-06-01"), found.get(0).date());
            assertEquals(LEAGUE, found.get(0).competition());
            assertEquals(2, found.get(1).homeGoals());
        }

        @Test
        @DisplayName("Scenario: state suffix and accents do not block team search")
        void nameVariants() {
            Queries q = fixture();
            assertEquals(3, q.findMatches("Palmeiras", null, null, null, null, null).size());
            assertEquals(5, q.findMatches("flamengo rj", null, null, null, null, null).size());
        }

        @Test
        @DisplayName("Scenario: filter by competition and season")
        void competitionAndSeason() {
            Queries q = fixture();
            assertEquals(1, q.findMatches("Palmeiras", null, "Copa do Brasil", null, null, null).size());
            assertEquals(4, q.findMatches(null, null, "Brasileirao", 2023, null, null).size());
        }

        @Test
        @DisplayName("Scenario: filter by date range")
        void dateRange() {
            List<Match> found = fixture().findMatches("Flamengo", null, null, null,
                    LocalDate.parse("2023-06-01"), LocalDate.parse("2023-07-31"));
            assertEquals(2, found.size());
        }
    }

    @Nested
    @DisplayName("Feature: Team queries")
    class TeamQueries {

        @Test
        @DisplayName("Scenario: team record in a season, home games only")
        void homeRecord() {
            // Given the fixture dataset
            // When I request Flamengo's home record in 2023 in the league
            TeamRecord r = fixture().teamRecord("Flamengo", LEAGUE, 2023, Queries.Venue.HOME);
            // Then I receive wins, draws, losses and goals for only the home games
            assertEquals(2, r.played());
            assertEquals(1, r.wins());
            assertEquals(1, r.draws());
            assertEquals(0, r.losses());
            assertEquals(3, r.goalsFor());
            assertEquals(2, r.goalsAgainst());
            assertEquals(50.0, r.winRate() * 100, 0.001);
        }

        @Test
        @DisplayName("Scenario: team record counts both venues across competitions")
        void allVenues() {
            TeamRecord r = fixture().teamRecord("Flamengo", null, null, Queries.Venue.ANY);
            assertEquals(5, r.played());
            assertEquals(2, r.wins());
            assertEquals(2, r.draws());
            assertEquals(1, r.losses());
        }

        @Test
        @DisplayName("Scenario: compare two teams head-to-head")
        void headToHead() {
            // When I compare Flamengo and Palmeiras head-to-head
            Queries.HeadToHead h = fixture().headToHead("Flamengo", "Palmeiras");
            // Then the record is from Flamengo's perspective across all their meetings
            assertEquals(3, h.record().played());
            assertEquals(1, h.record().wins());
            assertEquals(1, h.record().draws());
            assertEquals(1, h.record().losses());
            assertEquals(3, h.matches().size());
        }
    }

    @Nested
    @DisplayName("Feature: Competition standings")
    class Standings {

        @Test
        @DisplayName("Scenario: league table is calculated from match results")
        void table() {
            // When I request the 2023 league table
            List<TeamRecord> table = fixture().standings(LEAGUE, 2023);
            // Then teams are ranked by points: Flamengo (3+1+1 = 5) first
            assertEquals("Flamengo", table.get(0).team());
            assertEquals(5, table.get(0).points());
            assertEquals(3, table.size());
            assertTrue(table.get(0).points() >= table.get(1).points());
        }
    }

    @Nested
    @DisplayName("Feature: Statistical analysis")
    class Statistics {

        @Test
        @DisplayName("Scenario: average goals and result rates in the league")
        void goalStats() {
            Queries.GoalStats s = fixture().goalStats(LEAGUE, null);
            assertEquals(4, s.matches());
            assertEquals(2.0, s.averageGoals(), 0.0001);
            assertEquals(0.5, s.homeWinRate(), 0.0001);
            assertEquals(0.5, s.drawRate(), 0.0001);
            assertEquals(0.0, s.awayWinRate(), 0.0001);
        }

        @Test
        @DisplayName("Scenario: biggest wins ranked by margin")
        void biggestWins() {
            List<Match> top = fixture().biggestWins(null, 1);
            assertEquals(3, top.get(0).margin());
        }
    }

    @Nested
    @DisplayName("Feature: Player queries")
    class PlayerQueries {

        @Test
        @DisplayName("Scenario: search players by name, highest rated first")
        void searchByName() {
            List<Player> found = fixture().searchPlayers("barbosa", null, null, null, null, 10);
            assertEquals(1, found.size());
            assertEquals("Gabriel Barbosa", found.get(0).name());
        }

        @Test
        @DisplayName("Scenario: Brazilian players at a club, sorted by rating")
        void brazilianAtClub() {
            List<Player> found = fixture().searchPlayers(null, "Brazil", "Flamengo", null, null, 10);
            assertEquals(2, found.size());
            assertEquals(85, found.get(0).overall());
        }

        @Test
        @DisplayName("Scenario: Brazilian players grouped by Brazilian club")
        void playersByClub() {
            List<Queries.PlayerSummary> rows = fixture().brazilianPlayersByClub();
            assertEquals(1, rows.size(), "Real Madrid is not a Brazilian club in this dataset");
            assertEquals("Flamengo", rows.get(0).club());
            assertEquals(2, rows.get(0).players());
            assertEquals(77.5, rows.get(0).averageOverall(), 0.0001);
        }
    }

    @Nested
    @DisplayName("Feature: Real provided data")
    class RealData {

        static Queries real;

        @BeforeAll
        static void load() throws IOException {
            real = new Queries(DataLoader.load(Path.of("data/kaggle")));
        }

        @Test
        @DisplayName("Scenario: Flamengo 2019 league standings match the known result")
        void flamengo2019() {
            // Given the provided Brasileirão files
            // When I calculate the 2019 table
            TeamRecord top = real.standings(LEAGUE, 2019).get(0);
            // Then Flamengo are champions with 90 points (28W 6D 4L)
            assertEquals("Flamengo", top.team());
            assertEquals(90, top.points());
            assertEquals(28, top.wins());
            assertEquals(6, top.draws());
            assertEquals(4, top.losses());
        }

        @Test
        @DisplayName("Scenario: overlapping sources are not double counted")
        void noDuplicates() {
            long flaVsFlu2019 = real.findMatches("Flamengo", "Fluminense", LEAGUE, 2019, null, null).size();
            assertEquals(2, flaVsFlu2019);
        }

        @Test
        @DisplayName("Scenario: Flamengo vs Fluminense head-to-head is answerable")
        void flaFlu() {
            Queries.HeadToHead h = real.headToHead("Flamengo", "Fluminense");
            assertTrue(h.record().played() > 20, "dataset holds many Fla-Flu meetings");
            assertEquals(h.record().played(), h.record().wins() + h.record().draws() + h.record().losses());
        }

        @Test
        @DisplayName("Scenario: Brazilian players at Brazilian clubs are found")
        void brazilianPlayers() {
            assertTrue(real.brazilianPlayersByClub().size() > 10);
            assertFalse(real.searchPlayers("Neymar", null, null, null, null, 5).isEmpty());
        }
    }
}
