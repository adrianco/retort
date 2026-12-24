package com.brazil.mcp;

import java.time.LocalDate;
import java.util.*;
import java.util.stream.Collectors;

/** Query and aggregation layer over loaded SoccerData. All team matching is normalization-aware. */
public final class QueryService {
    private final DataLoader.SoccerData data;

    public QueryService(DataLoader.SoccerData data) { this.data = data; }
    public DataLoader.SoccerData data() { return data; }

    public static String normalizeCompetition(String c) {
        if (c == null || c.isBlank()) return null;
        String n = TeamNormalizer.stripAccents(c).toLowerCase(Locale.ROOT).trim();
        if (n.contains("libertadores")) return "Copa Libertadores";
        if (n.contains("brasil") && n.contains("cup")) return "Copa do Brasil";
        if (n.contains("copa do brasil")) return "Copa do Brasil";
        if (n.contains("brasileirao") || n.contains("serie a") || n.equals("brasileiro")) return "Brasileirão";
        if (n.contains("copa") && n.contains("brasil")) return "Copa do Brasil";
        return c.trim();
    }

    public static boolean competitionMatches(String matchComp, String query) {
        if (query == null || query.isBlank()) return true;
        String want = normalizeCompetition(query);
        if (matchComp == null) return false;
        String got = normalizeCompetition(matchComp);
        if (want.equals(got)) return true;
        // BR-Football tournament values like "Serie A" -> normalized above; fall back to substring.
        return TeamNormalizer.stripAccents(matchComp).toLowerCase(Locale.ROOT)
            .contains(TeamNormalizer.stripAccents(want).toLowerCase(Locale.ROOT));
    }

    public List<Match> searchMatches(String team, String opponent, String competition, Integer season,
                                     LocalDate from, LocalDate to, int limit) {
        return data.matches().stream()
            .filter(m -> competitionMatches(m.competition(), competition))
            .filter(m -> season == null || Objects.equals(m.season(), season))
            .filter(m -> from == null || (m.date() != null && !m.date().isBefore(from)))
            .filter(m -> to == null || (m.date() != null && !m.date().isAfter(to)))
            .filter(m -> team == null || TeamNormalizer.matches(m.homeTeam(), team) || TeamNormalizer.matches(m.awayTeam(), team))
            .filter(m -> opponent == null || TeamNormalizer.matches(m.homeTeam(), opponent) || TeamNormalizer.matches(m.awayTeam(), opponent))
            .filter(m -> team == null || opponent == null || isPair(m, team, opponent))
            .limit(limit <= 0 ? 50 : limit)
            .toList();
    }

    private static boolean isPair(Match m, String a, String b) {
        return (TeamNormalizer.matches(m.homeTeam(), a) && TeamNormalizer.matches(m.awayTeam(), b))
            || (TeamNormalizer.matches(m.homeTeam(), b) && TeamNormalizer.matches(m.awayTeam(), a));
    }

    public record HeadToHead(List<Match> matches, int aWins, int bWins, int draws) {
        public String summary(String a, String b) {
            StringBuilder sb = new StringBuilder();
            sb.append(TeamNormalizer.display(a)).append(" vs ").append(TeamNormalizer.display(b))
              .append(": ").append(aWins).append(" wins, ").append(bWins).append(" wins, ").append(draws).append(" draws")
              .append(" (").append(matches.size()).append(" matches)\n");
            for (Match m : matches) sb.append("- ").append(m.describe()).append('\n');
            return sb.toString().strip();
        }
    }

    public HeadToHead headToHead(String a, String b, String competition, Integer season) {
        List<Match> ms = searchMatches(a, b, competition, season, null, null, 0)
            .stream().limit(10000).toList();
        int aw = 0, bw = 0, dr = 0;
        for (Match m : ms) {
            if (m.homeGoals() == m.awayGoals()) dr++;
            else if (TeamNormalizer.matches(m.homeTeam(), a) && m.homeGoals() > m.awayGoals()) aw++;
            else if (TeamNormalizer.matches(m.awayTeam(), a) && m.awayGoals() > m.homeGoals()) aw++;
            else bw++;
        }
        return new HeadToHead(ms, aw, bw, dr);
    }

    public Optional<Match> lastMatchBetween(String a, String b) {
        List<Match> ms = headToHead(a, b, null, null).matches();
        return ms.stream().max(Comparator.comparing(Match::date, Comparator.nullsLast(Comparator.naturalOrder())));
    }

    public List<Match> matchesByTeam(String team, Integer season, String competition) {
        return searchMatches(team, null, competition, season, null, null, 10000);
    }

    public record TeamStats(String team, int matches, int wins, int draws, int losses, int goalsFor, int goalsAgainst) {
        public int goalDifference() { return goalsFor - goalsAgainst; }
        public double winRate() { return matches == 0 ? 0 : 100.0 * wins / matches; }
        public String format(String venue, Integer season, String competition) {
            StringBuilder sb = new StringBuilder();
            sb.append(TeamNormalizer.display(team)).append(' ').append(venue).append(" record");
            if (season != null) sb.append(" (").append(season).append(')');
            if (competition != null) sb.append(' ').append(competition);
            sb.append(":\n- Matches: ").append(matches)
              .append("\n- Wins: ").append(wins).append(", Draws: ").append(draws).append(", Losses: ").append(losses)
              .append("\n- Goals For: ").append(goalsFor).append(", Goals Against: ").append(goalsAgainst)
              .append("\n- Win rate: ").append(String.format(Locale.ROOT, "%.1f%%", winRate()));
            return sb.toString();
        }
    }

    public TeamStats teamStats(String team, Integer season, String competition, String venue) {
        int w = 0, d = 0, l = 0, gf = 0, ga = 0, n = 0;
        String display = TeamNormalizer.display(team);
        for (Match m : matchesByTeam(team, season, competition)) {
            boolean home = TeamNormalizer.matches(m.homeTeam(), team);
            boolean away = TeamNormalizer.matches(m.awayTeam(), team);
            if ("home".equals(venue) && !home) continue;
            if ("away".equals(venue) && !away) continue;
            if (!home && !away) continue;
            n++;
            int scored = home ? m.homeGoals() : m.awayGoals();
            int conceded = home ? m.awayGoals() : m.homeGoals();
            gf += scored; ga += conceded;
            if (scored > conceded) w++; else if (scored == conceded) d++; else l++;
        }
        return new TeamStats(display, n, w, d, l, gf, ga);
    }

    public record Standing(String team, int played, int wins, int draws, int losses, int goalsFor, int goalsAgainst, int points) {
        public int goalDifference() { return goalsFor - goalsAgainst; }
        public String format(int rank) {
            return rank + ". " + team + " - " + points + " pts (" + wins + "W, " + draws + "D, " + losses + "L)"
                + " - GF " + goalsFor + ", GA " + goalsAgainst + ", GD " + goalDifference();
        }
    }

    public List<Standing> standings(Integer season, String competition) {
        Map<String, int[]> acc = new LinkedHashMap<>(); // played,w,d,l,gf,ga
        Map<String, String> display = new HashMap<>();
        for (Match m : data.matches()) {
            if (season != null && !Objects.equals(m.season(), season)) continue;
            if (!competitionMatches(m.competition(), competition)) continue;
            addStanding(acc, display, m.homeKey(), m.homeTeam(), m.homeGoals(), m.awayGoals());
            addStanding(acc, display, m.awayKey(), m.awayTeam(), m.awayGoals(), m.homeGoals());
        }
        List<Standing> out = new ArrayList<>();
        acc.forEach((key, v) -> out.add(new Standing(display.get(key), v[0], v[1], v[2], v[3], v[4], v[5], v[1] * 3 + v[2])));
        out.sort(Comparator.comparingInt(Standing::points).reversed()
            .thenComparingInt(Standing::goalDifference).reversed()
            .thenComparingInt(Standing::goalsFor).reversed()
            .thenComparing(Standing::team));
        return out;
    }

    private static void addStanding(Map<String, int[]> acc, Map<String, String> display, String key, String teamName, int scored, int conceded) {
        display.putIfAbsent(key, TeamNormalizer.display(teamName));
        int[] v = acc.computeIfAbsent(key, k -> new int[6]);
        v[0]++; v[4] += scored; v[5] += conceded;
        if (scored > conceded) v[1]++; else if (scored == conceded) v[2]++; else v[3]++;
    }

    public record Aggregate(int matches, double averageGoalsPerMatch, double homeWinRate, double awayWinRate, double drawRate,
                            int totalGoals, int homeWins, int awayWins, int draws) {}

    public Aggregate aggregate(Integer season, String competition) {
        int n = 0, tg = 0, hw = 0, aw = 0, dr = 0;
        for (Match m : data.matches()) {
            if (season != null && !Objects.equals(m.season(), season)) continue;
            if (!competitionMatches(m.competition(), competition)) continue;
            n++; tg += m.homeGoals() + m.awayGoals();
            if (m.homeGoals() > m.awayGoals()) hw++; else if (m.homeGoals() < m.awayGoals()) aw++; else dr++;
        }
        return n == 0 ? new Aggregate(0, 0, 0, 0, 0, 0, 0, 0, 0)
            : new Aggregate(n, (double) tg / n, 100.0 * hw / n, 100.0 * aw / n, 100.0 * dr / n, tg, hw, aw, dr);
    }

    public List<Match> biggestWins(int limit, String competition) {
        return data.matches().stream()
            .filter(m -> competitionMatches(m.competition(), competition))
            .sorted(Comparator.comparingInt((Match m) -> Math.abs(m.homeGoals() - m.awayGoals())).reversed()
                .thenComparing(Match::date, Comparator.nullsLast(Comparator.naturalOrder())))
            .limit(limit <= 0 ? 10 : limit).toList();
    }

    public List<Map.Entry<String, Integer>> topTeamsByGoals(Integer season, String competition, int limit) {
        Map<String, Integer> gf = new LinkedHashMap<>(); Map<String, String> disp = new HashMap<>();
        for (Match m : matchesFiltered(season, competition)) {
            disp.putIfAbsent(m.homeKey(), m.homeTeam()); disp.putIfAbsent(m.awayKey(), m.awayTeam());
            gf.merge(m.homeKey(), m.homeGoals(), Integer::sum);
            gf.merge(m.awayKey(), m.awayGoals(), Integer::sum);
        }
        return gf.entrySet().stream()
            .sorted((a, b) -> b.getValue().compareTo(a.getValue()))
            .limit(limit <= 0 ? 10 : limit)
            .map(e -> Map.entry(disp.get(e.getKey()), e.getValue())).toList();
    }

    public List<TeamStats> bestHomeRecords(Integer season, String competition, int limit) {
        Map<String, String> seen = new LinkedHashMap<>();
        for (Match m : matchesFiltered(season, competition)) seen.putIfAbsent(m.homeKey(), m.homeTeam());
        List<TeamStats> stats = seen.values().stream().map(t -> teamStats(t, season, competition, "home")).toList();
        return stats.stream().filter(s -> s.matches() >= 3)
            .sorted(Comparator.comparingDouble(TeamStats::winRate).reversed()
                .thenComparingInt(TeamStats::matches).reversed())
            .limit(limit <= 0 ? 10 : limit).toList();
    }

    private List<Match> matchesFiltered(Integer season, String competition) {
        return data.matches().stream()
            .filter(m -> season == null || Objects.equals(m.season(), season))
            .filter(m -> competitionMatches(m.competition(), competition)).toList();
    }

    // ---- Players ----
    public static Set<String> positionGroup(String group) {
        if (group == null) return null;
        String g = TeamNormalizer.stripAccents(group).toLowerCase(Locale.ROOT);
        return switch (g) {
            case "forwards", "forward", "attackers", "attacker", "strikers" ->
                Set.of("ST", "LW", "RW", "CF", "LF", "RF", "LS", "RS");
            case "midfielders", "midfielder", "mids" ->
                Set.of("CAM", "LAM", "RAM", "CM", "LCM", "RCM", "CDM", "LDM", "RDM", "LM", "RM", "AMF");
            case "defenders", "defender", "backs", "defence", "defense" ->
                Set.of("CB", "LCB", "RCB", "LB", "RB", "LWB", "RWB");
            case "goalkeepers", "goalkeeper", "gk", "keepers" -> Set.of("GK");
            default -> null;
        };
    }

    public List<Player> searchPlayers(String name, String nationality, String club, String position, String positionGroup,
                                      Integer minOverall, int limit) {
        Set<String> groupSet = positionGroup(positionGroup);
        return data.players().stream()
            .filter(p -> name == null || TeamNormalizer.stripAccents(p.name()).toLowerCase(Locale.ROOT)
                .contains(TeamNormalizer.stripAccents(name).toLowerCase(Locale.ROOT)))
            .filter(p -> nationality == null || p.nationality() != null
                && p.nationality().equalsIgnoreCase(nationality))
            .filter(p -> club == null || (p.club() != null && TeamNormalizer.matches(p.club(), club)
                || (p.club() != null && TeamNormalizer.key(p.club()).contains(TeamNormalizer.key(club)))))
            .filter(p -> position == null || position.equalsIgnoreCase(p.position()))
            .filter(p -> groupSet == null || (p.position() != null && groupSet.contains(p.position())))
            .filter(p -> minOverall == null || (p.overall() != null && p.overall() >= minOverall))
            .sorted(Comparator.comparing(Player::overall, Comparator.nullsLast(Comparator.naturalOrder())).reversed())
            .limit(limit <= 0 ? 20 : limit).toList();
    }

    public List<Player> topRated(String nationality, String club, int limit) {
        return searchPlayers(null, nationality, club, null, null, null, limit <= 0 ? 10 : limit);
    }

    public List<String> competitionsForTeam(String team) {
        return matchesByTeam(team, null, null).stream().map(Match::competition)
            .filter(Objects::nonNull).distinct().sorted().toList();
    }

    public Map<String, Object> datasetInfo() {
        Map<String, Object> info = new LinkedHashMap<>();
        info.put("matches", data.matches().size());
        info.put("players", data.players().size());
        info.put("raw_counts", new LinkedHashMap<>(data.rawCounts()));
        info.put("competitions", data.matches().stream().map(Match::competition)
            .filter(Objects::nonNull).distinct().sorted().toList());
        return info;
    }
}
