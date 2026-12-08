package brazilsoccer.mcp;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class TeamNamesTest {

    @Test
    void Given_state_suffix_When_parsed_Then_state_is_separated_from_name() {
        Team t = TeamNames.parse("Palmeiras-SP", null);
        assertEquals("palmeiras", t.key());
        assertEquals("SP", t.state());
        assertEquals("Palmeiras-SP", t.label());
    }

    @Test
    void Given_accents_and_spaces_When_normalised_Then_they_compare_equal() {
        assertEquals(TeamNames.parse("São Paulo", null).key(), TeamNames.parse("Sao Paulo", null).key());
        assertEquals("gremio", TeamNames.parse("Grêmio", null).key());
    }

    @Test
    void Given_parenthesised_country_or_description_When_parsed_Then_they_are_dropped() {
        assertEquals("nacional", TeamNames.parse("Nacional (URU)", null).key());
        assertEquals("boavista sport club", TeamNames.parse(
                "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", null).key());
        assertEquals(null, TeamNames.parse("Barcelona-EQU", null).state());
    }

    @Test
    void Given_a_fallback_state_column_When_name_has_no_suffix_Then_state_is_used() {
        assertEquals("MG", TeamNames.parse("Atletico", "mg").state());
    }

    @Test
    void Given_short_query_When_matched_Then_it_finds_full_club_names() {
        Team corinthians = TeamNames.parse("Sport Club Corinthians Paulista", null);
        assertTrue(TeamNames.matches(corinthians, "Corinthians"));
        assertTrue(TeamNames.matches(corinthians, "corinthians paulista"));
        assertFalse(TeamNames.matches(corinthians, "Palmeiras"));
    }

    @Test
    void Given_a_state_in_the_query_When_matched_Then_other_states_do_not_match() {
        Team atleticoMg = TeamNames.parse("Atlético-MG", null);
        assertTrue(TeamNames.matches(atleticoMg, "Atletico-MG"));
        assertFalse(TeamNames.matches(atleticoMg, "Atletico-PR"));
        assertTrue(TeamNames.matches(atleticoMg, "Atletico"));
    }

    @Test
    void Given_club_name_from_fifa_When_compared_Then_word_containment_is_used() {
        assertTrue(TeamNames.clubMatches(TeamNames.normalise("CR Flamengo"), "flamengo"));
        assertFalse(TeamNames.clubMatches(TeamNames.normalise("Liverpool"), "flamengo"));
    }

    @Test
    void Given_club_suffix_that_is_not_a_state_When_parsed_Then_it_stays_in_the_name() {
        Team fortaleza = TeamNames.parse("Fortaleza FC", null);
        assertEquals(null, fortaleza.state());
        assertEquals("fortaleza fc", fortaleza.key());
        assertEquals("Botafogo", TeamNames.parse("Botafogo RJ", null).name());
    }

    @Test
    void Given_athletico_and_atletico_spellings_When_normalised_Then_they_are_one_club() {
        assertEquals(TeamNames.parse("Atlético-PR", null).key(), TeamNames.parse("Athletico-PR", null).key());
    }
}
