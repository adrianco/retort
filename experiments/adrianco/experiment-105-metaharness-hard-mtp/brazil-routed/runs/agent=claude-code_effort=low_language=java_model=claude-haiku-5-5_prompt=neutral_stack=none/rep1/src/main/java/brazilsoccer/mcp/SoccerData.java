package brazilsoccer.mcp;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * All loaded data: de-duplicated matches from the five match files and players from the FIFA file.
 *
 * <p>The match files overlap (e.g. Brasileirão 2012-2019 appears in two files), so matches are
 * de-duplicated on competition + date + home club + away club. Files are applied in the order
 * listed in {@link #load(Path)}; the first occurrence wins.
 */
public final class SoccerData {

    public static final String SERIE_A = "Brasileirão Serie A";
    public static final String SERIE_B = "Brasileirão Serie B";
    public static final String SERIE_C = "Brasileirão Serie C";
    public static final String COPA_DO_BRASIL = "Copa do Brasil";
    public static final String LIBERTADORES = "Copa Libertadores";

    public static final String FILE_BRASILEIRAO = "Brasileirao_Matches.csv";
    public static final String FILE_NOVO_BRASILEIRAO = "novo_campeonato_brasileiro.csv";
    public static final String FILE_CUP = "Brazilian_Cup_Matches.csv";
    public static final String FILE_LIBERTADORES = "Libertadores_Matches.csv";
    public static final String FILE_BR_FOOTBALL = "BR-Football-Dataset.csv";
    public static final String FILE_FIFA = "fifa_data.csv";

    private static final Pattern ISO_DATE = Pattern.compile("^\\d{4}-\\d{2}-\\d{2}.*");
    private static final Pattern BR_DATE = Pattern.compile("^\\d{2}/\\d{2}/\\d{4}$");

    private final List<Match> matches;
    private final List<Player> players;
    private final Set<String> brazilianClubKeys;
    private final Map<String, Integer> matchesPerSource;
    private final int skippedRows;

    SoccerData(List<Match> matches, List<Player> players, Set<String> brazilianClubKeys,
               Map<String, Integer> matchesPerSource, int skippedRows) {
        this.matches = List.copyOf(matches);
        this.players = List.copyOf(players);
        this.brazilianClubKeys = Set.copyOf(brazilianClubKeys);
        this.matchesPerSource = Map.copyOf(matchesPerSource);
        this.skippedRows = skippedRows;
    }

    public List<Match> matches() {
        return matches;
    }

    public List<Player> players() {
        return players;
    }

    /** Normalised keys of clubs that play in the Brazilian domestic competitions in the match data. */
    public Set<String> brazilianClubKeys() {
        return brazilianClubKeys;
    }

    /** Number of matches contributed by each source file after de-duplication. */
    public Map<String, Integer> matchesPerSource() {
        return matchesPerSource;
    }

    /** Rows skipped because of a missing or unparsable date or score. */
    public int skippedRows() {
        return skippedRows;
    }

    /** Loads every CSV file from {@code dataDir}. Fails fast if any required file is missing. */
    public static SoccerData load(Path dataDir) throws IOException {
        for (String file : List.of(FILE_BRASILEIRAO, FILE_NOVO_BRASILEIRAO, FILE_CUP, FILE_LIBERTADORES,
                FILE_BR_FOOTBALL, FILE_FIFA)) {
            if (!Files.isRegularFile(dataDir.resolve(file))) {
                throw new IllegalStateException("Required data file not found: " + dataDir.resolve(file));
            }
        }
        MatchIndex unique = new MatchIndex();
        Map<String, Integer> perSource = new LinkedHashMap<>();
        int[] skipped = {0};
        Set<String> brazilianClubs = new HashSet<>();

        loadBrasileirao(dataDir.resolve(FILE_BRASILEIRAO), unique, perSource, skipped, brazilianClubs);
        loadNovoBrasileirao(dataDir.resolve(FILE_NOVO_BRASILEIRAO), unique, perSource, skipped, brazilianClubs);
        loadCup(dataDir.resolve(FILE_CUP), unique, perSource, skipped, brazilianClubs);
        loadLibertadores(dataDir.resolve(FILE_LIBERTADORES), unique, perSource, skipped);
        loadBrFootball(dataDir.resolve(FILE_BR_FOOTBALL), unique, perSource, skipped, brazilianClubs);

        List<Match> matches = unifyStates(unique.matches());
        matches.sort(Comparator.comparing(Match::date).thenComparing(m -> m.home().key()));
        List<Player> players = loadPlayers(dataDir.resolve(FILE_FIFA), skipped);
        return new SoccerData(matches, players, brazilianClubs, perSource, skipped[0]);
    }

    // ---------- match files ----------

    private static void loadBrasileirao(Path file, MatchIndex unique, Map<String, Integer> perSource,
                                        int[] skipped, Set<String> clubs) throws IOException {
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            addMatch(unique, perSource, skipped, clubs, FILE_BRASILEIRAO,
                    row.get("datetime"), SERIE_A, row.get("season"),
                    "Round " + row.get("round"),
                    row.get("home_team"), row.get("home_team_state"),
                    row.get("away_team"), row.get("away_team_state"),
                    row.get("home_goal"), row.get("away_goal"));
        }
    }

    private static void loadNovoBrasileirao(Path file, MatchIndex unique, Map<String, Integer> perSource,
                                            int[] skipped, Set<String> clubs) throws IOException {
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            addMatch(unique, perSource, skipped, clubs, FILE_NOVO_BRASILEIRAO,
                    row.get("Data"), SERIE_A, row.get("Ano"),
                    "Round " + row.get("Rodada"),
                    row.get("Equipe_mandante"), row.get("Mandante_UF"),
                    row.get("Equipe_visitante"), row.get("Visitante_UF"),
                    row.get("Gols_mandante"), row.get("Gols_visitante"));
        }
    }

    private static void loadCup(Path file, MatchIndex unique, Map<String, Integer> perSource,
                                int[] skipped, Set<String> clubs) throws IOException {
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            addMatch(unique, perSource, skipped, clubs, FILE_CUP,
                    row.get("datetime"), COPA_DO_BRASIL, row.get("season"),
                    "Round " + row.get("round"),
                    row.get("home_team"), null,
                    row.get("away_team"), null,
                    row.get("home_goal"), row.get("away_goal"));
        }
    }

    private static void loadLibertadores(Path file, MatchIndex unique, Map<String, Integer> perSource,
                                         int[] skipped) throws IOException {
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            addMatch(unique, perSource, skipped, null, FILE_LIBERTADORES,
                    row.get("datetime"), LIBERTADORES, row.get("season"),
                    blankToNull(row.get("stage")),
                    row.get("home_team"), null,
                    row.get("away_team"), null,
                    row.get("home_goal"), row.get("away_goal"));
        }
    }

    private static void loadBrFootball(Path file, MatchIndex unique, Map<String, Integer> perSource,
                                       int[] skipped, Set<String> clubs) throws IOException {
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            String tournament = row.get("tournament");
            String competition = switch (tournament == null ? "" : tournament.trim()) {
                case "Serie A" -> SERIE_A;
                case "Serie B" -> SERIE_B;
                case "Serie C" -> SERIE_C;
                case "Copa do Brasil" -> COPA_DO_BRASIL;
                default -> null;
            };
            if (competition == null) {
                skipped[0]++;
                continue;
            }
            addMatch(unique, perSource, skipped, clubs, FILE_BR_FOOTBALL,
                    row.get("date"), competition, null, null,
                    row.get("home"), null,
                    row.get("away"), null,
                    row.get("home_goal"), row.get("away_goal"));
        }
    }

    /** Adds one match row, de-duplicating on competition + date + clubs. Malformed rows are counted. */
    private static void addMatch(MatchIndex unique, Map<String, Integer> perSource, int[] skipped,
                                 Set<String> clubs, String source, String dateText, String competition,
                                 String seasonText, String stage, String homeName, String homeState,
                                 String awayName, String awayState, String homeGoalsText,
                                 String awayGoalsText) {
        LocalDate date = parseDate(dateText);
        Integer homeGoals = parseGoals(homeGoalsText);
        Integer awayGoals = parseGoals(awayGoalsText);
        if (date == null || homeGoals == null || awayGoals == null || blankToNull(homeName) == null
                || blankToNull(awayName) == null) {
            skipped[0]++;
            return;
        }
        Team home = TeamNames.parse(homeName, homeState);
        Team away = TeamNames.parse(awayName, awayState);
        int season = seasonText == null || seasonText.isBlank() ? date.getYear() : parseYear(seasonText, date);
        Match match = new Match(date, competition, season, stage, home, away, homeGoals, awayGoals, source);
        if (!unique.addIfNew(match)) {
            return;
        }
        perSource.merge(source, 1, Integer::sum);
        if (clubs != null) {
            clubs.add(home.key());
            clubs.add(away.key());
        }
    }

    /**
     * Gives every club whose name appears with exactly one state anywhere in the data that state,
     * so "Flamengo" in a file without state columns becomes "Flamengo-RJ".
     */
    static List<Match> unifyStates(List<Match> matches) {
        Map<String, Set<String>> statesByKey = new HashMap<>();
        for (Match m : matches) {
            for (Team t : List.of(m.home(), m.away())) {
                if (t.state() != null) {
                    statesByKey.computeIfAbsent(t.key(), k -> new HashSet<>()).add(t.state());
                }
            }
        }
        List<Match> result = new ArrayList<>(matches.size());
        for (Match m : matches) {
            result.add(new Match(m.date(), m.competition(), m.season(), m.stage(),
                    resolveState(m.home(), statesByKey), resolveState(m.away(), statesByKey),
                    m.homeGoals(), m.awayGoals(), m.source()));
        }
        return result;
    }

    private static Team resolveState(Team t, Map<String, Set<String>> statesByKey) {
        if (t.state() != null) {
            return t;
        }
        Set<String> states = statesByKey.get(t.key());
        return states != null && states.size() == 1 ? new Team(t.key(), states.iterator().next(), t.name()) : t;
    }

    /**
     * Index of matches seen so far. Two rows are the same match when competition and score agree, the dates
     * are at most one day apart, and each club name is compatible with the other's (equal, or one's words
     * contained in the other's):
     * "Atletico-MG" and "Atletico Mineiro" are compatible.
     */
    static final class MatchIndex {
        private final Map<String, List<Match>> byScore = new LinkedHashMap<>();
        private final List<Match> ordered = new ArrayList<>();

        boolean addIfNew(Match m) {
            String bucket = m.competition() + "|" + m.homeGoals() + "-" + m.awayGoals();
            List<Match> candidates = byScore.computeIfAbsent(bucket, k -> new ArrayList<>());
            for (Match c : candidates) {
                // Some files date a match one day apart from the others, so allow a one-day difference.
                boolean sameDay = Math.abs(ChronoUnit.DAYS.between(c.date(), m.date())) <= 1;
                if (sameDay && clubsCompatible(c.home(), m.home()) && clubsCompatible(c.away(), m.away())) {
                    return false;
                }
            }
            candidates.add(m);
            ordered.add(m);
            return true;
        }

        List<Match> matches() {
            return ordered;
        }

        private static boolean clubsCompatible(Team a, Team b) {
            if (a.state() != null && b.state() != null && !a.state().equals(b.state())) {
                return false; // same name, different states: different clubs (Atletico-MG vs Atletico-PR)
            }
            if (a.key().equals(b.key())) {
                return true;
            }
            Set<String> ta = TeamNames.tokens(a.key());
            Set<String> tb = TeamNames.tokens(b.key());
            return ta.containsAll(tb) || tb.containsAll(ta);
        }
    }

    private static int parseYear(String text, LocalDate fallback) {
        try {
            return Integer.parseInt(text.trim());
        } catch (NumberFormatException e) {
            return fallback.getYear();
        }
    }

    /** Accepts ISO ("2023-09-24", "2012-05-19 18:30:00") and Brazilian ("29/03/2003") dates. */
    static LocalDate parseDate(String text) {
        if (text == null) {
            return null;
        }
        String t = text.trim();
        try {
            if (ISO_DATE.matcher(t).matches()) {
                return LocalDate.parse(t.substring(0, 10));
            }
            if (BR_DATE.matcher(t).matches()) {
                return LocalDate.of(Integer.parseInt(t.substring(6, 10)), Integer.parseInt(t.substring(3, 5)),
                        Integer.parseInt(t.substring(0, 2)));
            }
        } catch (DateTimeParseException | IllegalArgumentException e) {
            return null;
        }
        return null;
    }

    /** Parses goals written as "2", "2.0" or "" (missing). */
    static Integer parseGoals(String text) {
        if (text == null || text.isBlank()) {
            return null;
        }
        try {
            double d = Double.parseDouble(text.trim());
            if (d < 0 || d != Math.floor(d)) {
                return null;
            }
            return (int) d;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    private static String blankToNull(String s) {
        return s == null || s.isBlank() ? null : s.trim();
    }

    // ---------- player file ----------

    private static List<Player> loadPlayers(Path file, int[] skipped) throws IOException {
        List<Player> players = new ArrayList<>();
        Map<String, Double> cache = new HashMap<>();
        for (Map<String, String> row : Csv.readWithHeader(file)) {
            Integer overall = parseGoals(row.get("Overall"));
            String name = blankToNull(row.get("Name"));
            if (overall == null || name == null) {
                skipped[0]++;
                continue;
            }
            players.add(new Player(
                    name,
                    parseGoals(row.get("Age")),
                    blankToNull(row.get("Nationality")),
                    overall,
                    parseGoals(row.get("Potential")),
                    blankToNull(row.get("Club")) == null ? "" : row.get("Club").trim(),
                    blankToNull(row.get("Position")) == null ? "" : row.get("Position").trim(),
                    parseGoals(row.get("Jersey Number")),
                    parseMoney(row.get("Value"), cache),
                    parseMoney(row.get("Wage"), cache)));
        }
        return Collections.unmodifiableList(players);
    }

    /** Parses FIFA money strings such as "€110.5M", "€565K", "€0". Returns null when unparsable. */
    static Double parseMoney(String text, Map<String, Double> cache) {
        if (text == null || text.isBlank()) {
            return null;
        }
        return cache.computeIfAbsent(text.trim(), t -> {
            String s = t.replace("€", "").replace(",", "").trim();
            double multiplier = 1;
            if (s.endsWith("M")) {
                multiplier = 1_000_000;
                s = s.substring(0, s.length() - 1);
            } else if (s.endsWith("K")) {
                multiplier = 1_000;
                s = s.substring(0, s.length() - 1);
            }
            try {
                return Double.parseDouble(s) * multiplier;
            } catch (NumberFormatException e) {
                return null;
            }
        });
    }
}
