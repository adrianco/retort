package brazilsoccer;

import java.io.IOException;
import java.nio.file.Path;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * Loads the six Kaggle CSV files from a data directory into a {@link Dataset}.
 * Malformed rows (missing date or goals) are skipped rather than failing the load.
 */
public final class DataLoader {

    static final String LEAGUE_A = "Brasileirão Série A";
    static final String LEAGUE_B = "Brasileirão Série B";
    static final String LEAGUE_C = "Brasileirão Série C";
    static final String CUP = "Copa do Brasil";
    static final String LIBERTADORES = "Copa Libertadores";

    private static final DateTimeFormatter ISO_DATE = DateTimeFormatter.ISO_LOCAL_DATE;
    private static final DateTimeFormatter BR_DATE = DateTimeFormatter.ofPattern("dd/MM/uuuu");

    private DataLoader() {
    }

    public static Dataset load(Path dir) throws IOException {
        Map<String, Integer> counts = new LinkedHashMap<>();
        List<Match> all = new ArrayList<>();

        // Priority order: earlier sources win when the same match appears in several files.
        all.addAll(track(counts, "Brasileirao_Matches.csv", loadBrasileirao(dir.resolve("Brasileirao_Matches.csv"))));
        all.addAll(track(counts, "novo_campeonato_brasileiro.csv", loadHistorical(dir.resolve("novo_campeonato_brasileiro.csv"))));
        all.addAll(track(counts, "Brazilian_Cup_Matches.csv", loadCup(dir.resolve("Brazilian_Cup_Matches.csv"))));
        all.addAll(track(counts, "Libertadores_Matches.csv", loadLibertadores(dir.resolve("Libertadores_Matches.csv"))));
        all.addAll(track(counts, "BR-Football-Dataset.csv", loadExtended(dir.resolve("BR-Football-Dataset.csv"))));

        List<Match> unique = deduplicate(all);

        Set<String> brazilianClubs = new HashSet<>();
        for (Match m : unique) {
            if (m.competition().startsWith("Brasileirão")) {
                brazilianClubs.add(m.homeKey());
                brazilianClubs.add(m.awayKey());
            }
        }

        List<Player> players = loadPlayers(dir.resolve("fifa_data.csv"));
        counts.put("fifa_data.csv", players.size());
        return new Dataset(unique, players, brazilianClubs, counts);
    }

    private static List<Match> track(Map<String, Integer> counts, String file, List<Match> rows) {
        counts.put(file, rows.size());
        return rows;
    }

    static List<Match> deduplicate(List<Match> matches) {
        Map<String, Match> byIdentity = new LinkedHashMap<>();
        for (Match m : matches) {
            byIdentity.putIfAbsent(m.identity(), m);
        }
        return new ArrayList<>(byIdentity.values());
    }

    // ---- per-file parsers ----------------------------------------------------------

    static List<Match> loadBrasileirao(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<LocalDate> date = parseDate(row.get("datetime"));
            Optional<int[]> goals = goals(row.get("home_goal"), row.get("away_goal"));
            if (date.isEmpty() || goals.isEmpty()) {
                continue;
            }
            out.add(build(date.get(), LEAGUE_A, row.get("season"), row.get("round"),
                    row.get("home_team"), row.get("away_team"), goals.get()));
        }
        return out;
    }

    static List<Match> loadHistorical(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<LocalDate> date = parseDate(row.get("Data"));
            Optional<int[]> goals = goals(row.get("Gols_mandante"), row.get("Gols_visitante"));
            if (date.isEmpty() || goals.isEmpty()) {
                continue;
            }
            out.add(build(date.get(), LEAGUE_A, row.get("Ano"), row.get("Rodada"),
                    row.get("Equipe_mandante"), row.get("Equipe_visitante"), goals.get()));
        }
        return out;
    }

    static List<Match> loadCup(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<LocalDate> date = parseDate(row.get("datetime"));
            Optional<int[]> goals = goals(row.get("home_goal"), row.get("away_goal"));
            if (date.isEmpty() || goals.isEmpty()) {
                continue;
            }
            out.add(build(date.get(), CUP, row.get("season"), row.get("round"),
                    row.get("home_team"), row.get("away_team"), goals.get()));
        }
        return out;
    }

    static List<Match> loadLibertadores(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<LocalDate> date = parseDate(row.get("datetime"));
            Optional<int[]> goals = goals(row.get("home_goal"), row.get("away_goal"));
            if (date.isEmpty() || goals.isEmpty()) {
                continue;
            }
            out.add(build(date.get(), LIBERTADORES, row.get("season"), row.get("stage"),
                    row.get("home_team"), row.get("away_team"), goals.get()));
        }
        return out;
    }

    static List<Match> loadExtended(Path file) throws IOException {
        List<Match> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<LocalDate> date = parseDate(row.get("date"));
            Optional<int[]> goals = goals(row.get("home_goal"), row.get("away_goal"));
            if (date.isEmpty() || goals.isEmpty()) {
                continue;
            }
            String competition = competitionFromTournament(row.get("tournament"));
            out.add(build(date.get(), competition, String.valueOf(date.get().getYear()), null,
                    row.get("home"), row.get("away"), goals.get()));
        }
        return out;
    }

    static List<Player> loadPlayers(Path file) throws IOException {
        List<Player> out = new ArrayList<>();
        for (var row : Csv.read(file)) {
            Optional<Integer> overall = integer(row.get("Overall"));
            Optional<Integer> id = integer(row.get("ID"));
            if (overall.isEmpty() || id.isEmpty() || row.get("Name").isBlank()) {
                continue;
            }
            out.add(new Player(
                    id.get(),
                    row.get("Name").trim(),
                    integer(row.get("Age")).orElse(0),
                    row.get("Nationality").trim(),
                    overall.get(),
                    integer(row.get("Potential")).orElse(overall.get()),
                    row.get("Club").trim(),
                    row.get("Position").trim(),
                    integer(row.get("Jersey Number"))));
        }
        return out;
    }

    // ---- helpers -------------------------------------------------------------------

    static String competitionFromTournament(String tournament) {
        String t = tournament == null ? "" : tournament.trim();
        return switch (t) {
            case "Serie A" -> LEAGUE_A;
            case "Serie B" -> LEAGUE_B;
            case "Serie C" -> LEAGUE_C;
            case "Copa do Brasil" -> CUP;
            default -> t;
        };
    }

    private static Match build(LocalDate date, String competition, String season, String round,
                               String home, String away, int[] goals) {
        return new Match(date, competition,
                integer(season).orElse(date.getYear()),
                blankToNull(round),
                TeamNames.displayName(home), TeamNames.displayName(away),
                TeamNames.key(home), TeamNames.key(away),
                goals[0], goals[1]);
    }

    /** Accepts ISO ("2023-09-24", "2012-05-19 18:30:00") and Brazilian ("29/03/2003") dates. */
    static Optional<LocalDate> parseDate(String raw) {
        if (raw == null || raw.isBlank()) {
            return Optional.empty();
        }
        String s = raw.trim();
        if (s.length() >= 10) {
            String head = s.substring(0, 10);
            try {
                return Optional.of(LocalDate.parse(head, ISO_DATE));
            } catch (DateTimeParseException ignored) {
                // fall through to Brazilian format
            }
            try {
                return Optional.of(LocalDate.parse(head, BR_DATE));
            } catch (DateTimeParseException ignored) {
                return Optional.empty();
            }
        }
        return Optional.empty();
    }

    /** Goals may be written as "2", "2.0" or be blank (unplayed). */
    static Optional<int[]> goals(String home, String away) {
        Optional<Integer> h = integer(home);
        Optional<Integer> a = integer(away);
        if (h.isEmpty() || a.isEmpty()) {
            return Optional.empty();
        }
        return Optional.of(new int[] {h.get(), a.get()});
    }

    static Optional<Integer> integer(String raw) {
        if (raw == null || raw.isBlank()) {
            return Optional.empty();
        }
        try {
            return Optional.of((int) Double.parseDouble(raw.trim()));
        } catch (NumberFormatException e) {
            return Optional.empty();
        }
    }

    private static String blankToNull(String s) {
        return s == null || s.isBlank() ? null : s.trim();
    }
}
