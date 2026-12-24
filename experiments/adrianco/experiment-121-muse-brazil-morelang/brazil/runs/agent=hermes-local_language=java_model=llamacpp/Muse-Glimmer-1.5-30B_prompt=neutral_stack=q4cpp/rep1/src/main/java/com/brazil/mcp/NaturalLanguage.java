package com.brazil.mcp;

import java.time.LocalDate;
import java.util.*;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Heuristic natural-language front end over QueryService. Handles the
 * question families in TASK.md (head-to-head, last match, team stats,
 * standings/champion, player lookup, top players, biggest wins,
 * averages, derbies, season comparison, competitions for a team).
 * Falls back to a team/player search summary rather than erroring.
 */
public final class NaturalLanguage {
    private final QueryService q;
    private static final Pattern YEAR = Pattern.compile("\\b(19|20)\\d{2}\\b");
    private static final Pattern CLUBS = Pattern.compile(
        "(?i)\\b(Flamengo|Fluminense|Palmeiras|Santos|Corinthians|São Paulo|Sao Paulo|Grêmio|Gremio|"
        + "Internacional|Cruzeiro|Atlético Mineiro|Atletico Mineiro|Athletico-PR|Athletico Paranaense|"
        + "Botafogo|Bahia|Vasco|Goiás|Goias|Fortaleza|Ceará|Ceara|Sport|America|Atlético|Atletico|"
        + "Palmeiras-SP|Flamengo-RJ)\\b");

    public NaturalLanguage(QueryService q) { this.q = q; }

    public String answer(String question) {
        if (question == null || question.isBlank()) return "Please ask a question about Brazilian soccer.";
        String lower = question.toLowerCase(Locale.ROOT);
        Integer year = firstYear(question);

        // Finals of a competition (round/stage contains "final")
        if (lower.contains("final")) {
            String comp = competitionHint(question);
            var finals = q.data().matches().stream()
                .filter(m -> QueryService.competitionMatches(m.competition(), comp))
                .filter(m -> (m.round() != null && m.round().toLowerCase(Locale.ROOT).contains("final"))
                    || (m.stage() != null && m.stage().toLowerCase(Locale.ROOT).contains("final")))
                .sorted(Comparator.comparing(Match::date, Comparator.nullsLast(Comparator.naturalOrder())))
                .limit(20).toList();
            if (!finals.isEmpty()) return "Finals:\n" + finals.stream().map(m -> "- " + m.describe()).reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Biggest wins
        if (lower.contains("biggest") && lower.contains("win")) {
            var wins = q.biggestWins(10, competitionHint(question));
            return "Biggest victories:\n" + wins.stream().map(m -> "- " + m.describe()).reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Average goals / home win rate
        if (lower.contains("average") && lower.contains("goal")) {
            var a = q.aggregate(year, competitionHint(question));
            return String.format(Locale.ROOT,
                "Matches: %d, Average goals per match: %.2f, Home win rate: %.1f%%, Away win rate: %.1f%%, Draw rate: %.1f%%, Total goals: %d",
                a.matches(), a.averageGoalsPerMatch(), a.homeWinRate(), a.awayWinRate(), a.drawRate(), a.totalGoals());
        }
        // Champion / standings
        if ((lower.contains("who won") || lower.contains("champion") || lower.contains("standings") || lower.contains("table"))
                && year != null) {
            var st = q.standings(year, competitionHint(question));
            if (st.isEmpty()) return "No standings available for season " + year + ".";
            StringBuilder sb = new StringBuilder(year + " " + (competitionHint(question) == null ? "" : competitionHint(question))
                + " standings:\n");
            for (int i = 0; i < Math.min(10, st.size()); i++) sb.append(st.get(i).format(i + 1)).append('\n');
            if (lower.contains("who won") || lower.contains("champion")) sb.append("Champion: ").append(st.get(0).team());
            return sb.toString().strip();
        }
        // Top players (nationality / club)
        if ((lower.contains("top") || lower.contains("highest-rated") || lower.contains("best") || lower.contains("rated"))
                && lower.contains("player")) {
            String nat = lower.contains("brazil") ? "Brazil" : null;
            String club = firstClub(question);
            if (club != null && nat != null && !lower.contains("brazilian players at")) {
                // "highest-rated players at Flamengo" -> club only (dataset clubs are international)
            }
            var ps = q.topRated(nat, club, 10);
            if (ps.isEmpty()) return "No matching players found.";
            return ps.stream().map(p -> "- " + p.describe()).reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Who is <name>? / player lookup by name
        Matcher wm = Pattern.compile("(?i)(?:who is|tell me about|find|show)\\s+(?:all\\s+)?([A-Z][A-Za-zÀ-ÿ'\\- ]+?)(?:\\?|$)").matcher(question.trim());
        if (lower.startsWith("who is") || lower.startsWith("tell me about")) {
            String name = question.replaceFirst("(?i)^(?:who is|tell me about)\\s+", "").replace("?", "").trim();
            var ps = q.searchPlayers(name, null, null, null, null, null, 5);
            if (!ps.isEmpty()) return ps.stream().map(p -> "- " + p.describe()).reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Players at a club / by nationality
        if (lower.contains("player") || lower.contains("players") || lower.contains("forward")
                || lower.contains("midfielder") || lower.contains("defender") || lower.contains("goalkeeper")
                || lower.contains("strikers")) {
            String club = firstClub(question);
            String group = null;
            if (lower.contains("forward") || lower.contains("strikers")) group = "forwards";
            else if (lower.contains("midfielder")) group = "midfielders";
            else if (lower.contains("defender")) group = "defenders";
            else if (lower.contains("goalkeeper")) group = "goalkeepers";
            String nat = lower.contains("brazilian") || lower.contains("brazil") ? "Brazil" : null;
            var ps = q.searchPlayers(null, nat, club, null, group, null, 20);
            if (!ps.isEmpty()) return "Players:\n" + ps.stream().map(p -> "- " + p.describe()).reduce("", (a, b) -> a + b + "\n").strip();
            return "No players matched that filter.";
        }
        // Last match between two teams
        if ((lower.contains("last") || lower.contains("most recent")) && lower.contains("between") || lower.contains("last play")) {
            String[] pair = extractPair(question);
            if (pair != null) {
                return q.lastMatchBetween(pair[0], pair[1])
                    .map(m -> "Most recent match: " + m.describe()).orElse("No matches found between " + pair[0] + " and " + pair[1] + ".");
            }
        }
        // Head-to-head / vs / compare two teams
        String[] pair = extractPair(question);
        if (pair != null && (lower.contains("vs") || lower.contains("versus") || lower.contains("head-to-head")
                || lower.contains("head to head") || lower.contains("compare") || lower.contains("derby")
                || lower.contains("matches between") || lower.contains("between"))) {
            var h = q.headToHead(pair[0], pair[1], competitionHint(question), year);
            return h.summary(pair[0], pair[1]);
        }
        // Derbies in a year
        if (lower.contains("derb")) {
            var derbies = List.of(new String[][]{
                {"Flamengo", "Fluminense"}, {"Palmeiras", "São Paulo"}, {"Corinthians", "Palmeiras"},
                {"Santos", "Palmeiras"}, {"Grêmio", "Internacional"}, {"Atlético Mineiro", "Cruzeiro"}});
            StringBuilder sb = new StringBuilder("Derbies" + (year != null ? " in " + year : "") + ":\n");
            for (String[] d : derbies) {
                var h = q.headToHead(d[0], d[1], null, year);
                if (!h.matches().isEmpty()) sb.append("- ").append(d[0]).append(" vs ").append(d[1]).append(": ")
                    .append(h.matches().size()).append(" matches (").append(h.aWins()).append("-").append(h.bWins())
                    .append(", ").append(h.draws()).append(" draws)\n");
            }
            return sb.toString().strip();
        }
        // Best home / away record
        if ((lower.contains("best home") || lower.contains("best away")) ) {
            var best = q.bestHomeRecords(year, competitionHint(question), 10);
            return "Best home records:\n" + best.stream()
                .map(s -> "- " + s.team() + ": " + String.format(Locale.ROOT, "%.1f%%", s.winRate())
                    + " win rate (" + s.wins() + "W " + s.draws() + "D " + s.losses() + "L)")
                .reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Most goals by a team in a season
        if (lower.contains("most goals") || lower.contains("scored the most")) {
            var top = q.topTeamsByGoals(year, competitionHint(question), 10);
            return "Teams by goals scored:\n" + top.stream()
                .map(e -> "- " + e.getKey() + ": " + e.getValue() + " goals").reduce("", (a, b) -> a + b + "\n").strip();
        }
        // Competitions a team played in
        if (lower.contains("competition") && lower.contains("played")) {
            String team = firstClub(question);
            if (team != null) return TeamNormalizer.display(team) + " has played in: "
                + String.join(", ", q.competitionsForTeam(team));
        }
        // Season comparison
        if (lower.contains("compare") && countYears(question) >= 2) {
            List<Integer> years = allYears(question);
            StringBuilder sb = new StringBuilder("Season comparison:\n");
            for (int y : years) {
                var a = q.aggregate(y, competitionHint(question));
                sb.append("- ").append(y).append(": ").append(a.matches()).append(" matches, avg goals ")
                    .append(String.format(Locale.ROOT, "%.2f", a.averageGoalsPerMatch()))
                    .append(", home win rate ").append(String.format(Locale.ROOT, "%.1f%%", a.homeWinRate())).append('\n');
            }
            return sb.toString().strip();
        }
        // Team stats / home record
        String team = firstClub(question);
        if (team != null && (lower.contains("record") || lower.contains("statistic") || lower.contains("stats")
                || lower.contains("home record") || lower.contains("away record") || lower.contains("played") || lower.contains("matches"))) {
            String venue = lower.contains("home") ? "home" : lower.contains("away") ? "away" : "all";
            var s = q.teamStats(team, year, competitionHint(question), venue);
            if (s.matches() == 0) return "No matches found for " + team + (year != null ? " in " + year : "") + ".";
            return s.format(venue, year, competitionHint(question));
        }
        // Fallback: team match search, else player search, else help.
        if (team != null) {
            var ms = q.matchesByTeam(team, year, competitionHint(question));
            if (!ms.isEmpty()) {
                StringBuilder sb = new StringBuilder("Matches for " + TeamNormalizer.display(team) + ":\n");
                for (Match m : ms.stream().limit(10).toList()) sb.append("- ").append(m.describe()).append('\n');
                if (ms.size() > 10) sb.append("- ... (").append(ms.size() - 10).append(" more matches)");
                return sb.toString().strip();
            }
        }
        return "I couldn't answer that from the loaded data. Try asking about matches, head-to-head records, "
            + "team statistics, standings, biggest wins, averages, or players (e.g. \"Who is Gabriel Barbosa?\", "
            + "\"Show me all Flamengo vs Fluminense matches\", \"Who won the 2019 Brasileirão?\").";
    }

    private static String competitionHint(String question) {
        String l = question.toLowerCase(Locale.ROOT);
        if (l.contains("libertadores")) return "Copa Libertadores";
        if (l.contains("copa do brasil") || l.contains("brazilian cup")) return "Copa do Brasil";
        if (l.contains("brasileirão") || l.contains("brasileirao") || l.contains("serie a")) return "Brasileirão";
        return null;
    }

    private static String firstClub(String question) {
        Matcher m = CLUBS.matcher(question);
        return m.find() ? m.group(1) : null;
    }

    private static String[] extractPair(String question) {
        Matcher m = Pattern.compile("(?i)\\b([A-Z][A-Za-zÀ-ÿ ]*?)\\s+(?:vs|versus)\\s+([A-Z][A-Za-zÀ-ÿ ]+?)(?=\\s+in\\b|\\s+from\\b|\\s*\\?|$)").matcher(question);
        if (m.find()) return new String[]{m.group(1).trim(), m.group(2).trim()};
        // "between X and Y"
        Matcher b = Pattern.compile("(?i)between\\s+([A-Z][A-Za-zÀ-ÿ ]+?)\\s+and\\s+([A-Z][A-Za-zÀ-ÿ ]+?)(?=\\s+in\\b|\\s+from\\b|\\s*\\?|$)").matcher(question);
        if (b.find()) return new String[]{b.group(1).trim(), b.group(2).trim()};
        // "X (last) play/played/face/faced Y"
        Matcher play = Pattern.compile("(?i)\\b([A-Z][A-Za-zÀ-ÿ ]*?)\\s+(?:last\\s+)?(?:play|played|face|faced)\\s+([A-Z][A-Za-zÀ-ÿ ]+?)(?=\\s+in\\b|\\s+from\\b|\\s*\\?|$)").matcher(question);
        if (play.find()) return new String[]{play.group(1).trim(), play.group(2).trim()};
        // "compare/head-to-head X and Y" (or any question naming two known clubs)
        if (question.toLowerCase(Locale.ROOT).contains("compare")
                || question.toLowerCase(Locale.ROOT).contains("head-to-head")
                || question.toLowerCase(Locale.ROOT).contains("head to head")) {
            List<String> clubs = new ArrayList<>();
            Matcher cm = CLUBS.matcher(question);
            while (cm.find() && clubs.size() < 2) clubs.add(cm.group(1).trim());
            if (clubs.size() == 2) return clubs.toArray(new String[0]);
        }
        return null;
    }

    private static Integer firstYear(String s) {
        Matcher m = YEAR.matcher(s);
        return m.find() ? Integer.parseInt(m.group()) : null;
    }
    private static List<Integer> allYears(String s) {
        List<Integer> out = new ArrayList<>();
        Matcher m = YEAR.matcher(s);
        while (m.find()) out.add(Integer.parseInt(m.group()));
        return out;
    }
    private static int countYears(String s) { return allYears(s).size(); }
}
