package brazilsoccer.mcp;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.time.LocalDate;
import java.util.List;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** BDD-style scenarios over a small hand-checked dataset (see {@link Fixtures}). */
class SoccerQueriesScenariosTest {

    @TempDir
    Path tmp;

    private SoccerQueries queries;

    @BeforeEach
    void givenTheMatchDataIsLoaded() throws Exception {
        queries = new SoccerQueries(SoccerData.load(Fixtures.writeDataset(tmp.resolve("data"))));
    }

    @Test
    void Scenario_Find_matches_between_two_teams() {
        // Given the match data is loaded (fixture)
        // When I search for matches between "Flamengo" and "Fluminense"
        List<Match> found = queries.findMatches(new SoccerQueries.MatchFilter("Flamengo", "Fluminense",
                SoccerQueries.Venue.ANY, null, null, null, null, null));
        // Then I receive both meetings once each, even though two files contain the 2019 round-22 game
        assertEquals(2, found.size());
        // And each match has a date, scores and competition
        Match first = found.get(0);
        assertEquals(LocalDate.of(2019, 5, 28), first.date());
        assertEquals(SoccerData.SERIE_A, first.competition());
        assertEquals(1, first.homeGoals()); // Fluminense 1-0 Flamengo on 2019-05-28 (home side = Fluminense)
        assertEquals(0, first.awayGoals());
        assertEquals("2019-09-03", found.get(1).date().toString());
        assertEquals("2019-09-03: Flamengo-RJ 2-1 Fluminense-RJ (Brasileirão Serie A Round 22)",
                found.get(1).describe());
    }

    @Test
    void Scenario_Team_statistics_for_a_season() {
        // Given the match data is loaded
        // When I request Flamengo's record in the 2019 Brasileirão
        SoccerQueries.Record r = queries.teamRecord(new SoccerQueries.MatchFilter("Flamengo", null,
                SoccerQueries.Venue.ANY, null, null, "Brasileirão", 2019, null));
        // Then I receive wins, draws, losses and goals; the BR-Football copy of the 2019-10-27 match is not double counted
        assertEquals(4, r.played());
        assertEquals(2, r.wins());
        assertEquals(1, r.draws());
        assertEquals(1, r.losses());
        assertEquals(6, r.goalsFor());
        assertEquals(3, r.goalsAgainst());
    }

    @Test
    void Scenario_Home_record_only_counts_home_games() {
        SoccerQueries.Record home = queries.teamRecord(new SoccerQueries.MatchFilter("Flamengo", null,
                SoccerQueries.Venue.HOME, null, null, "Brasileirão", 2019, null));
        assertEquals(2, home.played());
        assertEquals(2, home.wins());
    }

    @Test
    void Scenario_Head_to_head_record() {
        SoccerQueries.HeadToHead h = queries.headToHead("Flamengo", "Fluminense", null);
        assertEquals(2, h.matches().size());
        assertEquals(1, h.winsA());
        assertEquals(0, h.draws());
        assertEquals(1, h.winsB());
        assertEquals(2, h.goalsA());
        assertEquals(2, h.goalsB());
    }

    @Test
    void Scenario_Standings_are_calculated_from_results() {
        // When I request the 2019 Serie A table
        List<SoccerQueries.StandingRow> table = queries.standings(SoccerData.SERIE_A, 2019);
        // Then Flamengo is top with 7 points (2W 1D 1L) and Palmeiras second with 6
        assertEquals("Flamengo-RJ", table.get(0).team());
        assertEquals(7, table.get(0).points());
        assertEquals("Palmeiras-SP", table.get(1).team());
        assertEquals(6, table.get(1).points());
        // And the table has every Serie A club of that season exactly once
        assertEquals(8, table.size());
        assertEquals(1, table.stream().filter(r -> r.team().startsWith("Atlético-MG")).count());
    }

    @Test
    void Scenario_Finals_are_found_in_cup_and_libertadores() {
        // When I search for finals
        List<Match> finals = queries.findMatches(new SoccerQueries.MatchFilter(null, null,
                SoccerQueries.Venue.ANY, null, null, null, 2019, "final"));
        // Then the Copa do Brasil games of the last round and the Libertadores final are returned
        assertEquals(3, finals.size());
        assertTrue(finals.stream().anyMatch(m -> m.competition().equals(SoccerData.LIBERTADORES)));
        assertTrue(finals.stream().filter(m -> m.competition().equals(SoccerData.COPA_DO_BRASIL)).count() == 2);
    }

    @Test
    void Scenario_Competition_alias_selects_the_right_file() {
        assertEquals(2, queries.findMatches(new SoccerQueries.MatchFilter(null, null, SoccerQueries.Venue.ANY,
                null, null, "Libertadores", null, null)).size());
        assertEquals(3, queries.findMatches(new SoccerQueries.MatchFilter(null, null, SoccerQueries.Venue.ANY,
                null, null, "Copa do Brasil", 2019, null)).size());
    }

    @Test
    void Scenario_Team_names_with_variants_are_one_team() {
        // Given "Sao Paulo" appears in one file and "São Paulo" in another
        // When I search for "São Paulo"
        List<Match> found = queries.findMatches(new SoccerQueries.MatchFilter("São Paulo", null,
                SoccerQueries.Venue.ANY, null, null, null, null, null));
        // Then the matches from every file are returned
        assertEquals(2, found.size());
    }

    @Test
    void Scenario_Date_range_filter() {
        List<Match> found = queries.findMatches(new SoccerQueries.MatchFilter(null, null, SoccerQueries.Venue.ANY,
                LocalDate.of(2019, 6, 1), LocalDate.of(2019, 6, 30), SoccerData.SERIE_A, null, null));
        assertEquals(3, found.size());
        assertFalse(found.stream().anyMatch(m -> m.date().getMonthValue() != 6));
    }

    @Test
    void Scenario_Statistics_average_goals_and_biggest_wins() {
        SoccerQueries.Statistics s = queries.statistics(SoccerQueries.MatchFilter.any(), 1);
        assertEquals(queries.findMatches(SoccerQueries.MatchFilter.any()).size(), s.matches());
        assertTrue(s.averageGoalsPerMatch() > 0);
        assertEquals(1, s.biggestWins().size());
        assertEquals(3, Math.abs(s.biggestWins().get(0).homeGoals() - s.biggestWins().get(0).awayGoals()));
    }

    @Test
    void Scenario_Rank_teams_by_wins() {
        List<SoccerQueries.Record> ranked = queries.rankTeams(SoccerQueries.Metric.WINS, 2019, null, 1, 3);
        assertEquals("Flamengo-RJ", ranked.get(0).team());
        assertEquals(5, ranked.get(0).wins());
    }

    @Test
    void Scenario_Player_search_by_name() {
        List<Player> found = queries.findPlayers(new SoccerQueries.PlayerFilter("Gabriel Barbosa", null, null,
                null, null, null, false), 10);
        assertEquals(1, found.size());
        assertEquals(82, found.get(0).overall());
    }

    @Test
    void Scenario_Player_search_by_club_and_position_group() {
        // When I search for forwards at Flamengo
        List<Player> forwards = queries.findPlayers(new SoccerQueries.PlayerFilter(null, null, "Flamengo",
                Player.PositionGroup.FORWARD, null, null, false), 10);
        // Then only the striker is returned
        assertEquals(List.of("Gabriel Barbosa"), forwards.stream().map(Player::name).toList());
        // And all Flamengo players are three
        assertEquals(3, queries.findPlayers(new SoccerQueries.PlayerFilter(null, null, "Flamengo", null, null,
                null, false), 10).size());
    }

    @Test
    void Scenario_Brazilian_players_at_Brazilian_clubs_join_match_and_player_data() {
        // When I summarise Brazilian players at Brazilian clubs
        List<SoccerQueries.ClubSummary> summary = queries.clubSummary(new SoccerQueries.PlayerFilter(null,
                "Brazil", null, null, null, null, true));
        // Then Liverpool (not a Brazilian club in the match data) is excluded
        assertEquals(List.of("CR Flamengo"), summary.stream().map(SoccerQueries.ClubSummary::club).toList());
        // And Flamengo's Brazilian players average (82 + 80) / 2
        assertEquals(81.0, summary.get(0).averageOverall());
        assertEquals(2, summary.get(0).players());
    }

    @Test
    void Scenario_Nationality_filter_without_club_restriction() {
        List<Player> brazilians = queries.findPlayers(new SoccerQueries.PlayerFilter(null, "brazil", null,
                null, null, null, false), 10);
        assertEquals(List.of("Alisson", "Fabinho", "Gabriel Barbosa", "Diego Ribas"),
                brazilians.stream().map(Player::name).toList());
    }
}
