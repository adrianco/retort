package brazilsoccer;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * Read-only query service over a {@link Dataset}. Every filter argument is optional:
 * pass {@code null} to ignore it. Team and competition arguments are matched
 * loosely (normalized, accent-insensitive, substring for competitions and
 * ambiguous team names).
 */
public final class Queries {

    public enum Venue { ANY, HOME, AWAY }

    public record GoalStats(int matches, double averageGoals, double homeWinRate, double drawRate,
                            double awayWinRate) {
    }

    public record PlayerSummary(String club, int players, double averageOverall) {
    }

    private final Dataset data;

    public Queries(Dataset data) {
        this.data = data;
    }

    // ---- matches -------------------------------------------------------------------

    /** Matches involving {@code team} (and/or {@code opponent}), newest first. */
    public List<Match> findMatches(String team, String opponent, String competition,
                                   Integer season, LocalDate from, LocalDate to) {
        Set<String> teamKeys = teamKeys(team);
        Set<String> opponentKeys = teamKeys(opponent);
        return data.matches().stream()
                .filter(m -> teamKeys == null || involves(m, teamKeys))
                .filter(m -> opponentKeys == null || involves(m, opponentKeys))
                .filter(m -> competition == null || competitionMatches(m, competition))
                .filter(m -> season == null || m.season() == season)
                .filter(m -> from == null || !m.date().isBefore(from))
                .filter(m -> to == null || !m.date().isAfter(to))
                .sorted(Comparator.comparing(Match::date).reversed())
                .toList();
    }

    /** Record for {@code team} over the filtered matches, optionally limited to home or away games. */
    public TeamRecord teamRecord(String team, String competition, Integer season, Venue venue) {
        Set<String> keys = teamKeys(team);
        String display = displayFor(keys, team);
        int w = 0, d = 0, l = 0, gf = 0, ga = 0, played = 0;
        for (Match m : data.matches()) {
            if (competition != null && !competitionMatches(m, competition)) continue;
            if (season != null && m.season() != season) continue;
            boolean home = keys != null && keys.contains(m.homeKey());
            boolean away = keys != null && keys.contains(m.awayKey());
            if (!home && !away) continue;
            if (venue == Venue.HOME && !home) continue;
            if (venue == Venue.AWAY && !away) continue;
            // If a team is on both sides (should not happen) count it once as home.
            boolean asHome = home;
            int own = asHome ? m.homeGoals() : m.awayGoals();
            int other = asHome ? m.awayGoals() : m.homeGoals();
            played++;
            gf += own;
            ga += other;
            if (own > other) w++;
            else if (own == other) d++;
            else l++;
        }
        return new TeamRecord(display, played, w, d, l, gf, ga);
    }

    /** Head-to-head record from {@code teamA}'s perspective, plus the matches (newest first). */
    public record HeadToHead(TeamRecord record, List<Match> matches) {
    }

    public HeadToHead headToHead(String teamA, String teamB) {
        List<Match> matches = findMatches(teamA, teamB, null, null, null, null);
        // Aggregate only over the head-to-head matches.
        Set<String> a = teamKeys(teamA);
        String display = displayFor(a, teamA);
        int w = 0, d = 0, l = 0, gf = 0, ga = 0;
        for (Match m : matches) {
            boolean aHome = a != null && a.contains(m.homeKey());
            int own = aHome ? m.homeGoals() : m.awayGoals();
            int other = aHome ? m.awayGoals() : m.homeGoals();
            gf += own;
            ga += other;
            if (own > other) w++;
            else if (own == other) d++;
            else l++;
        }
        return new HeadToHead(new TeamRecord(display, matches.size(), w, d, l, gf, ga), matches);
    }

    /** League table for one competition and season, sorted by points, then goal difference. */
    public List<TeamRecord> standings(String competition, int season) {
        Map<String, String> names = new LinkedHashMap<>();
        Map<String, int[]> agg = new LinkedHashMap<>(); // w, d, l, gf, ga, played
        for (Match m : data.matches()) {
            if (!competitionMatches(m, competition) || m.season() != season) continue;
            names.putIfAbsent(m.homeKey(), m.homeDisplay());
            names.putIfAbsent(m.awayKey(), m.awayDisplay());
            int[] h = agg.computeIfAbsent(m.homeKey(), k -> new int[6]);
            int[] a = agg.computeIfAbsent(m.awayKey(), k -> new int[6]);
            apply(h, m.homeGoals(), m.awayGoals());
            apply(a, m.awayGoals(), m.homeGoals());
        }
        List<TeamRecord> table = new ArrayList<>();
        for (var e : agg.entrySet()) {
            int[] v = e.getValue();
            table.add(new TeamRecord(names.get(e.getKey()), v[5], v[0], v[1], v[2], v[3], v[4]));
        }
        table.sort(Comparator.comparingInt(TeamRecord::points).reversed()
                .thenComparing(Comparator.comparingInt(TeamRecord::goalDifference).reversed())
                .thenComparing(Comparator.comparingInt(TeamRecord::goalsFor).reversed())
                .thenComparing(TeamRecord::team));
        return table;
    }

    /** Matches with the largest winning margin, widest first, then newest. */
    public List<Match> biggestWins(String competition, int limit) {
        return data.matches().stream()
                .filter(m -> competition == null || competitionMatches(m, competition))
                .filter(m -> m.homeGoals() != m.awayGoals())
                .sorted(Comparator.comparingInt(Match::margin).reversed()
                        .thenComparing(Match::date, Comparator.reverseOrder()))
                .limit(limit)
                .toList();
    }

    public GoalStats goalStats(String competition, Integer season) {
        List<Match> ms = data.matches().stream()
                .filter(m -> competition == null || competitionMatches(m, competition))
                .filter(m -> season == null || m.season() == season)
                .toList();
        if (ms.isEmpty()) {
            return new GoalStats(0, 0, 0, 0, 0);
        }
        long homeWins = ms.stream().filter(m -> m.homeGoals() > m.awayGoals()).count();
        long draws = ms.stream().filter(m -> m.homeGoals() == m.awayGoals()).count();
        long awayWins = ms.size() - homeWins - draws;
        double goals = ms.stream().mapToInt(Match::totalGoals).average().orElse(0);
        return new GoalStats(ms.size(), goals,
                (double) homeWins / ms.size(), (double) draws / ms.size(), (double) awayWins / ms.size());
    }

    // ---- players -------------------------------------------------------------------

    /** Player search; results sorted by overall rating, highest first. */
    public List<Player> searchPlayers(String name, String nationality, String club,
                                      String position, Integer minOverall, int limit) {
        String nameKey = name == null ? null : TeamNames.normalizeText(name);
        String natKey = nationality == null ? null : TeamNames.normalizeText(nationality);
        String clubKey = club == null ? null : TeamNames.key(club);
        String pos = position == null ? null : position.trim().toUpperCase(java.util.Locale.ROOT);
        return data.players().stream()
                .filter(p -> nameKey == null || TeamNames.normalizeText(p.name()).contains(nameKey))
                .filter(p -> natKey == null || TeamNames.normalizeText(p.nationality()).equals(natKey))
                .filter(p -> clubKey == null || TeamNames.key(p.club()).contains(clubKey))
                .filter(p -> pos == null || p.position().equalsIgnoreCase(pos))
                .filter(p -> minOverall == null || p.overall() >= minOverall)
                .sorted(Comparator.comparingInt(Player::overall).reversed().thenComparing(Player::name))
                .limit(limit)
                .toList();
    }

    /** Brazilian-nationality players grouped by Brazilian club, largest squads first. */
    public List<PlayerSummary> brazilianPlayersByClub() {
        Map<String, List<Player>> byClub = data.players().stream()
                .filter(p -> "brazil".equals(TeamNames.normalizeText(p.nationality())))
                .filter(p -> data.brazilianClubs().contains(TeamNames.key(p.club())))
                .collect(Collectors.groupingBy(p -> p.club().trim()));
        return byClub.entrySet().stream()
                .map(e -> new PlayerSummary(e.getKey(), e.getValue().size(),
                        e.getValue().stream().mapToInt(Player::overall).average().orElse(0)))
                .sorted(Comparator.comparingInt(PlayerSummary::players).reversed()
                        .thenComparing(PlayerSummary::club))
                .toList();
    }

    // ---- helpers -------------------------------------------------------------------

    /**
     * Resolves a user-supplied team name to the set of canonical keys it could mean.
     * Exact key match wins; otherwise any key containing the query is accepted.
     * Returns null when {@code team} is null (no filter).
     */
    Set<String> teamKeys(String team) {
        if (team == null || team.isBlank()) {
            return null;
        }
        String query = TeamNames.key(team);
        Set<String> all = new HashSet<>();
        data.matches().forEach(m -> {
            all.add(m.homeKey());
            all.add(m.awayKey());
        });
        if (all.contains(query)) {
            return Set.of(query);
        }
        Set<String> partial = all.stream().filter(k -> k.contains(query)).collect(Collectors.toSet());
        return partial.isEmpty() ? Set.of(query) : partial;
    }

    private String displayFor(Set<String> keys, String fallback) {
        if (keys == null) return fallback;
        for (Match m : data.matches()) {
            if (keys.contains(m.homeKey())) return m.homeDisplay();
            if (keys.contains(m.awayKey())) return m.awayDisplay();
        }
        return fallback;
    }

    private static boolean involves(Match m, Set<String> keys) {
        return keys.contains(m.homeKey()) || keys.contains(m.awayKey());
    }

    private static boolean competitionMatches(Match m, String query) {
        String q = TeamNames.normalizeText(query);
        String c = TeamNames.normalizeText(m.competition());
        return c.contains(q);
    }

    /** a = [wins, draws, losses, gf, ga, played]. */
    private static void apply(int[] a, int own, int other) {
        a[5]++;
        a[3] += own;
        a[4] += other;
        if (own > other) a[0]++;
        else if (own == other) a[1]++;
        else a[2]++;
    }
}
