package com.brazil.mcp;

import org.junit.jupiter.api.*;
import java.nio.file.Path;
import static org.junit.jupiter.api.Assertions.*;

class NaturalLanguageTest {
    static NaturalLanguage nl;
    @BeforeAll static void load() throws Exception {
        nl = new NaturalLanguage(new QueryService(new DataLoader().load(Path.of("src/test/resources/fixtures"))));
    }
    @Test void twentyQuestionsAnswered() {
        String[][] cases = {
            {"Show me all Flamengo vs Fluminense matches", "Flamengo"},
            {"What matches did Palmeiras play in 2023?", "Palmeiras"},
            {"When did Flamengo last play Corinthians?", "No matches found"},
            {"Who is Gabriel Barbosa?", "Gabriel Barbosa"},
            {"Which players play for Flamengo?", "Gabriel Barbosa"},
            {"What competitions has Palmeiras played in?", "Copa Libertadores"},
            {"Which team has the best home record?", "Best home records"},
            {"Who are the top Brazilian players?", "Neymar"},
            {"Compare Palmeiras and Santos head-to-head", "Palmeiras"},
            {"What's the average goals per match in the Brasileirão?", "Average goals per match"},
            {"Show me the biggest wins in the dataset", "Palmeiras 5-0 Fluminense"},
            {"Who won the 2023 Brasileirão?", "Flamengo"},
            {"Show the 2023 Brasileirão standings", "Flamengo"},
            {"Find all Copa do Brasil finals", "Final"},
            {"Who is Neymar Jr?", "Neymar Jr"},
            {"Find all Brazilian players in the dataset", "Neymar"},
            {"Show me all forwards from Flamengo", "Gabriel Barbosa"},
            {"Which team scored the most goals in Serie A 2023?", "Flamengo"},
            {"Compare the 2023 and 2003 seasons", "2023"},
            {"Show me all derbies in 2023", "derbies"},
        };
        assertEquals(20, cases.length);
        for (String[] c : cases) {
            String ans = nl.answer(c[0]);
            assertNotNull(ans); assertFalse(ans.isBlank(), c[0]);
            assertTrue(ans.toLowerCase().contains(c[1].toLowerCase()) || ans.contains(c[1]),
                c[0] + " -> " + ans);
        }
    }
}
