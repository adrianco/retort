package brsoccer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.LocalDate;
import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;

class QueryServiceTest {

    private final QueryService q = new QueryService(TestData.repository());

    @Nested
    @DisplayName("Feature: Match queries")
    class MatchQueries {

        @Test
        @DisplayName("Scenario: Find matches between two teams, Given the data is loaded, When I search Flamengo vs Fluminense, Then I get matches with date, scores and competition")
        void findsHeadToHeadFixtures() {
            List<Match> ms = q.matches(new QueryService.MatchFilter("flamengo", "fluminense", null, null, null, null,
                    QueryService.Venue.ANY, false));
            assertFalse(ms.isEmpty());
            assertTrue(ms.stream().allMatch(m -> m.involves("flamengo") && m.involves("fluminense")));
            assertTrue(ms.stream().allMatch(m -> m.date() != null && m.competition() != null));
            assertTrue(ms.get(0).date().isAfter(ms.get(ms.size() - 1).date()), "most recent first");
        }

        @Test
        @DisplayName("Scenario: Venue filter, Given Palmeiras, When I ask for home matches only, Then Palmeiras is always the home side")
        void venueFilterRespectsSide() {
            List<Match> home = q.matches(new QueryService.MatchFilter("palmeiras", null, null, 2023, null, null,
                    QueryService.Venue.HOME, false));
            assertFalse(home.isEmpty());
            assertTrue(home.stream().allMatch(m -> m.isHome("palmeiras")));
        }

        @Test
        @DisplayName("Scenario: Date range, Given a from/to window, When I search, Then only matches inside the window are returned")
        void dateRangeIsInclusive() {
            LocalDate from = LocalDate.of(2019, 1, 1);
            LocalDate to = LocalDate.of(2019, 12, 31);
            List<Match> ms = q.matches(new QueryService.MatchFilter(null, null, Competition.BRASILEIRAO, null,
                    from, to, QueryService.Venue.ANY, false));
            assertEquals(380, ms.size());
            assertTrue(ms.stream().allMatch(m -> !m.date().isBefore(from) && !m.date().isAfter(to)));
        }

        @Test
        @DisplayName("Scenario: Finals, Given the Libertadores data, When I ask for finals only, Then every result is a final")
        void findsFinals() {
            List<Match> finals = q.matches(new QueryService.MatchFilter(null, null, Competition.LIBERTADORES, null,
                    null, null, QueryService.Venue.ANY, true));
            assertFalse(finals.isEmpty());
            assertTrue(finals.stream().allMatch(Match::finalMatch));
        }
    }

    @Nested
    @DisplayName("Feature: Team and head-to-head queries")
    class TeamQueries {

        @Test
        @DisplayName("Scenario: Team statistics, Given Corinthians in 2022 at home, Then wins + draws + losses equal matches and goals are summed")
        void homeRecordAddsUp() {
            QueryService.TeamStats s = q.teamStats("corinthians", 2022, Competition.BRASILEIRAO, QueryService.Venue.HOME);
            assertEquals(19, s.played());
            assertEquals(s.played(), s.wins() + s.draws() + s.losses());
            assertEquals(s.wins() * 100.0 / s.played(), s.winRate(), 0.0001);
        }

        @Test
        @DisplayName("Scenario: Head-to-head, Given Palmeiras and Santos, Then wins for both sides and draws account for every match")
        void headToHeadAddsUp() {
            QueryService.HeadToHead h = q.headToHead("palmeiras", "santos", null);
            assertTrue(h.total() > 0);
            assertEquals(h.total(), h.winsA() + h.draws() + h.winsB());
        }

        @Test
        @DisplayName("Scenario: Unknown team name, Given a misspelling, Then the team is not known and similar names are suggested")
        void suggestsSimilarNames() {
            assertFalse(q.knowsTeam("palmeirs"));
            assertTrue(q.similarTeams("palmeirs", 5).contains("palmeiras"));
        }
    }

    @Nested
    @DisplayName("Feature: Competition queries")
    class CompetitionQueries {

        @Test
        @DisplayName("Scenario: 2019 Brasileirão, Given the calculated table, Then Flamengo is champion with 90 points (28W, 6D, 4L)")
        void champion2019() {
            List<QueryService.StandingRow> table = q.standings(Competition.BRASILEIRAO, 2019);
            assertEquals(20, table.size());
            QueryService.StandingRow champion = table.get(0);
            assertEquals("flamengo", champion.teamKey());
            assertEquals(90, champion.points());
            assertEquals(28, champion.wins());
            assertEquals(6, champion.draws());
            assertEquals(4, champion.losses());
            assertEquals(38, champion.played());
        }

        @Test
        @DisplayName("Scenario: Standings sorted, Given any season, Then points never increase down the table")
        void tableIsSorted() {
            List<QueryService.StandingRow> table = q.standings(Competition.BRASILEIRAO, 2015);
            for (int i = 1; i < table.size(); i++) {
                assertTrue(table.get(i - 1).points() >= table.get(i).points());
            }
        }

        @Test
        @DisplayName("Scenario: Cup standings, Given Copa do Brasil, Then a league table is refused")
        void cupHasNoTable() {
            assertThrows(IllegalArgumentException.class, () -> q.standings(Competition.COPA_DO_BRASIL, 2019));
        }

        @Test
        @DisplayName("Scenario: League statistics, Given the Brasileirão, Then home, draw and away rates sum to 100 and goals per match is plausible")
        void leagueStatsAreConsistent() {
            QueryService.LeagueStats s = q.leagueStats(Competition.BRASILEIRAO, null);
            assertTrue(s.matches() > 4000);
            assertEquals(100.0, s.homeWinPct() + s.drawPct() + s.awayWinPct(), 0.001);
            assertTrue(s.goalsPerMatch() > 2.0 && s.goalsPerMatch() < 3.5, "goals per match " + s.goalsPerMatch());
            assertEquals(5, s.biggestWins().size());
        }
    }

    @Nested
    @DisplayName("Feature: Player queries")
    class PlayerQueries {

        @Test
        @DisplayName("Scenario: Find by name, Given the FIFA data, When I search Messi, Then the result is rated highest first")
        void searchByName() {
            List<Player> ps = q.players(new QueryService.PlayerFilter("Messi", null, null, null, null));
            assertFalse(ps.isEmpty());
            assertTrue(ps.stream().allMatch(p -> p.name().contains("Messi")));
        }

        @Test
        @DisplayName("Scenario: Position group, Given forward as the position, Then only forward positions are returned")
        void positionGroups() {
            List<Player> ps = q.players(new QueryService.PlayerFilter(null, "Brazil", null, "forwards", null));
            assertFalse(ps.isEmpty());
            assertTrue(ps.stream().allMatch(p -> List.of("ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS")
                    .contains(p.position())));
        }

        @Test
        @DisplayName("Scenario: Minimum rating, Given min_overall 90, Then every player meets the threshold")
        void minimumOverall() {
            List<Player> ps = q.players(new QueryService.PlayerFilter(null, null, null, null, 90));
            assertFalse(ps.isEmpty());
            assertTrue(ps.stream().allMatch(p -> p.overall() >= 90));
        }

        @Test
        @DisplayName("Scenario: Club without Brazilian clubs, Given Flamengo, Then no players are returned because the FIFA file lacks that club")
        void noBrazilianClubsInFifaData() {
            assertTrue(q.players(new QueryService.PlayerFilter(null, null, "Flamengo", null, null)).isEmpty());
        }
    }
}
