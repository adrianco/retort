package brsoccer;

import java.io.IOException;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;

/**
 * In-memory store of all matches and players, loaded once from the CSV files in a data directory.
 * Matches from overlapping files (for example the Serie A seasons present in both the
 * Brasileirão and the Extended Statistics files) are de-duplicated on date, competition and teams.
 */
public final class Repository {

    private final List<Match> matches;
    private final List<Player> players;
    private final Set<String> teamKeys;

    private Repository(List<Match> matches, List<Player> players) {
        this.matches = List.copyOf(matches);
        this.players = List.copyOf(players);
        Set<String> keys = new TreeSet<>();
        for (Match m : matches) {
            keys.add(m.homeKey());
            keys.add(m.awayKey());
        }
        this.teamKeys = Set.copyOf(keys);
    }

    /** Loads every dataset file from {@code dir}. Missing files fail fast with an IOException. */
    public static Repository load(Path dir) throws IOException {
        List<Match> all = new ArrayList<>();
        all.addAll(loadBrasileirao(dir.resolve("Brasileirao_Matches.csv")));
        all.addAll(loadNovoCampeonato(dir.resolve("novo_campeonato_brasileiro.csv")));
        all.addAll(loadCopaDoBrasil(dir.resolve("Brazilian_Cup_Matches.csv")));
        all.addAll(loadLibertadores(dir.resolve("Libertadores_Matches.csv")));
        all.addAll(loadExtended(dir.resolve("BR-Football-Dataset.csv")));

        Map<String, Match> unique = new LinkedHashMap<>();
        for (Match m : all) {
            unique.putIfAbsent(m.identity(), m);
        }
        List<Match> sorted = new ArrayList<>(unique.values());
        sorted.sort(Comparator.comparing(Match::date).thenComparing(m -> m.competition().name()));

        List<Player> players = loadPlayers(dir.resolve("fifa_data.csv"));
        return new Repository(sorted, players);
    }

    public List<Match> matches() {
        return matches;
    }

    public List<Player> players() {
        return players;
    }

    public Set<String> teamKeys() {
        return teamKeys;
    }

    private static List<Match> loadBrasileirao(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (Map<String, String> r : Csv.read(file)) {
            add(out, build(tryDate(v(r, "datetime")), Competition.BRASILEIRAO,
                    intOf(v(r, "season")), "Round " + v(r, "round"),
                    v(r, "home_team"), v(r, "away_team"), v(r, "home_goal"), v(r, "away_goal"), false));
        }
        return out;
    }

    private static List<Match> loadNovoCampeonato(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (Map<String, String> r : Csv.read(file)) {
            add(out, build(tryDate(v(r, "Data")), Competition.BRASILEIRAO,
                    intOf(v(r, "Ano")), "Round " + v(r, "Rodada"),
                    v(r, "Equipe_mandante"), v(r, "Equipe_visitante"),
                    v(r, "Gols_mandante"), v(r, "Gols_visitante"), false));
        }
        return out;
    }

    private static List<Match> loadCopaDoBrasil(Path file) throws IOException {
        List<Map<String, String>> rows = Csv.read(file);
        Map<Integer, Integer> lastRoundBySeason = new HashMap<>();
        for (Map<String, String> r : rows) {
            lastRoundBySeason.merge(intOf(v(r, "season")), intOf(v(r, "round")), Math::max);
        }
        List<Match> out = new ArrayList<>();
        for (Map<String, String> r : rows) {
            int season = intOf(v(r, "season"));
            int round = intOf(v(r, "round"));
            boolean isFinal = round > 0 && round == lastRoundBySeason.get(season);
            add(out, build(tryDate(v(r, "datetime")), Competition.COPA_DO_BRASIL,
                    season, "Round " + round,
                    v(r, "home_team"), v(r, "away_team"), v(r, "home_goal"), v(r, "away_goal"), isFinal));
        }
        return out;
    }

    private static List<Match> loadLibertadores(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (Map<String, String> r : Csv.read(file)) {
            String stage = v(r, "stage");
            add(out, build(tryDate(v(r, "datetime")), Competition.LIBERTADORES,
                    intOf(v(r, "season")), stage,
                    v(r, "home_team"), v(r, "away_team"), v(r, "home_goal"), v(r, "away_goal"),
                    "final".equalsIgnoreCase(stage)));
        }
        return out;
    }

    private static List<Match> loadExtended(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (Map<String, String> r : Csv.read(file)) {
            Competition c = Competition.find(v(r, "tournament")).orElse(null);
            if (c == null) {
                continue;
            }
            LocalDate date = tryDate(v(r, "date"));
            if (date == null) {
                continue;
            }
            add(out, build(date, c, date.getYear(), "",
                    v(r, "home"), v(r, "away"), v(r, "home_goal"), v(r, "away_goal"), false));
        }
        return out;
    }

    private static List<Player> loadPlayers(Path file) throws IOException {
        List<Player> out = new ArrayList<>();
        for (Map<String, String> r : Csv.read(file)) {
            String name = v(r, "Name");
            if (name.isEmpty()) {
                continue;
            }
            out.add(new Player(
                    v(r, "ID"),
                    name,
                    intOf(v(r, "Age")),
                    v(r, "Nationality"),
                    intOf(v(r, "Overall")),
                    intOf(v(r, "Potential")),
                    v(r, "Club"),
                    v(r, "Position"),
                    v(r, "Jersey Number"),
                    v(r, "Value")));
        }
        return out;
    }

    /** Returns null for rows that cannot form a valid match (missing score, blank team, self-match). */
    private static Match build(LocalDate date, Competition c, int season, String round,
                               String home, String away, String homeGoals, String awayGoals, boolean isFinal) {
        String hk = Teams.key(home);
        String ak = Teams.key(away);
        Integer hg = goalsOf(homeGoals);
        Integer ag = goalsOf(awayGoals);
        if (date == null || hk.isEmpty() || ak.isEmpty() || hk.equals(ak) || hg == null || ag == null) {
            return null;
        }
        return new Match(date, c, season, round.trim(), hk, ak, hg, ag, isFinal);
    }

    private static void add(List<Match> out, Match m) {
        if (m != null) {
            out.add(m);
        }
    }

    /** Unparseable dates (placeholders such as "NA" for unplayed fixtures) yield null and the row is skipped. */
    private static LocalDate tryDate(String s) {
        try {
            return Dates.parse(s);
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    private static Integer goalsOf(String s) {
        try {
            return (int) Math.round(Double.parseDouble(s.trim()));
        } catch (NumberFormatException e) {
            return null;
        }
    }

    private static int intOf(String s) {
        try {
            return (int) Math.round(Double.parseDouble(s.trim()));
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private static String v(Map<String, String> row, String column) {
        return row.getOrDefault(column, "").trim();
    }
}
