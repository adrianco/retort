package com.brazil.mcp;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Loads all six Kaggle CSVs. Raw per-file counts are retained for the
 * dataset report; the queryable match list is de-duplicated on
 * (date, home, away, score) because the Brasileirão and historical
 * Brasileirão files (and BR-Football-Dataset) overlap. First-seen wins,
 * in priority order: Brasileirao, Brazilian Cup, Libertadores, historical
 * Brasileirão, BR-Football-Dataset.
 */
public final class DataLoader {
    public record SoccerData(List<Match> matches, List<Player> players, Map<String, Long> rawCounts, Map<String, String> fileCompetitions) {}

    private static final List<String> MATCH_FILES = List.of(
        "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
        "novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv");
    private static final Set<String> ALL_FILES = Set.of(
        "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
        "novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv", "fifa_data.csv");

    public SoccerData load(Path dir) throws IOException {
        Map<String, Long> counts = new LinkedHashMap<>();
        List<Match> raw = new ArrayList<>();
        for (String file : MATCH_FILES) {
            Path p = dir.resolve(file);
            if (!Files.exists(p)) continue;
            List<CsvParser.Row> rows = CsvParser.parseRows(p);
            counts.put(file, (long) rows.size());
            for (CsvParser.Row r : rows) {
                Match m = toMatch(file, r);
                if (m != null) raw.add(m);
            }
        }
        // De-duplicate, preserving priority order. The sources disagree by
        // a day on some fixtures (local vs UTC dates), so a duplicate is
        // the same teams + score with dates within 2 days, not an exact date.
        Map<String, List<Match>> byFixture = new LinkedHashMap<>();
        List<Match> deduped = new ArrayList<>();
        for (Match m : raw) {
            String fixture = m.homeKey() + "|" + m.awayKey() + "|" + m.homeGoals() + "-" + m.awayGoals();
            boolean dup = byFixture.getOrDefault(fixture, List.of()).stream()
                .anyMatch(prev -> prev.date() == null || m.date() == null
                    || Math.abs(java.time.temporal.ChronoUnit.DAYS.between(prev.date(), m.date())) <= 2);
            if (!dup) {
                deduped.add(m);
                byFixture.computeIfAbsent(fixture, k -> new ArrayList<>()).add(m);
            }
        }

        List<Player> players = new ArrayList<>();
        Path fifa = dir.resolve("fifa_data.csv");
        if (Files.exists(fifa)) {
            List<CsvParser.Row> rows = CsvParser.parseRows(fifa);
            counts.put("fifa_data.csv", (long) rows.size());
            for (CsvParser.Row r : rows) {
                Player pl = toPlayer(r);
                if (pl != null) players.add(pl);
            }
        }
        List<Match> matches = deduped;
        matches.sort((a, b) -> {
            int c = compareNulls(a.date(), b.date());
            return c != 0 ? c : a.homeTeam().compareTo(b.homeTeam());
        });
        Map<String, String> comps = Map.of(
            "Brasileirao_Matches.csv", "Brasileirão",
            "Brazilian_Cup_Matches.csv", "Copa do Brasil",
            "Libertadores_Matches.csv", "Copa Libertadores",
            "novo_campeonato_brasileiro.csv", "Brasileirão",
            "BR-Football-Dataset.csv", "various (tournament column)");
        return new SoccerData(matches, List.copyOf(players), counts, comps);
    }

    public boolean hasAllFiles(Path dir) {
        return ALL_FILES.stream().allMatch(f -> Files.exists(dir.resolve(f)));
    }

    private static int compareNulls(LocalDate a, LocalDate b) {
        if (a == null && b == null) return 0;
        if (a == null) return 1;
        if (b == null) return -1;
        return a.compareTo(b);
    }

    private static Match toMatch(String file, CsvParser.Row r) {
        try {
            String competition, home, away, dateRaw, round, stage;
            Integer season, hg, ag;
            if (file.equals("Brasileirao_Matches.csv")) {
                competition = "Brasileirão"; home = r.get("home_team"); away = r.get("away_team");
                dateRaw = r.get("datetime"); season = r.getInt("season"); round = r.get("round"); stage = "";
                hg = r.getInt("home_goal"); ag = r.getInt("away_goal");
            } else if (file.equals("Brazilian_Cup_Matches.csv")) {
                competition = "Copa do Brasil"; home = r.get("home_team"); away = r.get("away_team");
                dateRaw = r.get("datetime"); season = r.getInt("season"); round = r.get("round"); stage = "";
                hg = r.getInt("home_goal"); ag = r.getInt("away_goal");
            } else if (file.equals("Libertadores_Matches.csv")) {
                competition = "Copa Libertadores"; home = r.get("home_team"); away = r.get("away_team");
                dateRaw = r.get("datetime"); season = r.getInt("season"); round = r.get("round"); stage = r.get("stage");
                hg = r.getInt("home_goal"); ag = r.getInt("away_goal");
            } else if (file.equals("novo_campeonato_brasileiro.csv")) {
                competition = "Brasileirão"; home = r.get("Equipe_mandante"); away = r.get("Equipe_visitante");
                dateRaw = r.get("Data"); season = r.getInt("Ano"); round = r.get("Rodada"); stage = "";
                hg = r.getInt("Gols_mandante"); ag = r.getInt("Gols_visitante");
            } else { // BR-Football-Dataset.csv
                competition = r.get("tournament"); home = r.get("home"); away = r.get("away");
                dateRaw = r.get("date"); season = null; round = ""; stage = "";
                hg = r.getInt("home_goal"); ag = r.getInt("away_goal");
            }
            if (home.isBlank() || away.isBlank() || hg == null || ag == null) return null;
            LocalDate date = Dates.parseDate(dateRaw);
            if (season == null && date != null) season = date.getYear();
            return new Match(competition, TeamNormalizer.display(home), TeamNormalizer.display(away),
                hg, ag, season, round, stage, date, file, TeamNormalizer.key(home), TeamNormalizer.key(away));
        } catch (Exception e) {
            return null; // tolerate malformed rows
        }
    }

    private static Player toPlayer(CsvParser.Row r) {
        String name = r.get("Name");
        if (name.isBlank()) return null;
        String idRaw = r.get("ID");
        Long id = null;
        try { id = Long.parseLong(idRaw.split("\\.")[0]); } catch (Exception ignored) {}
        return new Player(id, name, r.getInt("Age"), r.get("Nationality"), r.getInt("Overall"),
            r.getInt("Potential"), r.get("Club"), r.get("Position"), r.getInt("Jersey Number"),
            r.get("Height"), r.get("Weight"));
    }
}
