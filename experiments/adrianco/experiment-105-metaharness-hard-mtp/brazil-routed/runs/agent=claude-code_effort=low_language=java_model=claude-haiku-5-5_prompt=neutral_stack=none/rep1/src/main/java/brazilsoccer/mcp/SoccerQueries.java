package brazilsoccer.mcp;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.TreeMap;
import java.util.function.Predicate;
import java.util.stream.Collectors;

/** Read-only analytics over a {@link SoccerData} snapshot. Thread-safe because the data is immutable. */
public final class SoccerQueries {

    /** Which side of the match the team must be on. */
    public enum Venue {
        ANY, HOME, AWAY;

        public static Venue parse(String text) {
            if (text == null || text.isBlank()) {
                return ANY;
            }
            return switch (text.trim().toLowerCase(Locale.ROOT)) {
                case "any", "either" -> ANY;
                case "home" -> HOME;
                case "away" -> AWAY;
                default -> throw new IllegalArgumentException("venue must be home, away or any");
            };
        }
    }

    /** Criteria for finding matches. Null or blank fields mean "no constraint". */
    public record MatchFilter(String team, String opponent, Venue venue, LocalDate from, LocalDate to,
                              String competition, Integer season, String stage) {
        public MatchFilter {
            venue = venue == null ? Venue.ANY : venue;
        }

        public static MatchFilter any() {
            return new MatchFilter(null, null, Venue.ANY, null, null, null, null, null);
        }
    }

    /** Win/draw/loss record for one team from one perspective. */
    public record Record(String team, int played, int wins, int draws, int losses, int goalsFor,
                         int goalsAgainst) {
        public double winRate() {
            return played == 0 ? 0 : (double) wins / played;
        }
    }

    /** One line of a league table. */
    public record StandingRow(String team, int played, int wins, int draws, int losses, int goalsFor,
                              int goalsAgainst, int points) {
        public int goalDifference() {
            return goalsFor - goalsAgainst;
        }
    }

    public record HeadToHead(String teamA, String teamB, List<Match> matches, int winsA, int draws,
                             int winsB, int goalsA, int goalsB) {
    }

    private final SoccerData data;
    /** Largest numeric round per competition and season; used to resolve "final" for cup-style competitions. */
    private final Map<String, Integer> maxRound;

    public SoccerQueries(SoccerData data) {
        this.data = Objects.requireNonNull(data, "data");
        this.maxRound = new HashMap<>();
        for (Match m : data.matches()) {
            Integer r = roundNumber(m.stage());
            if (r != null) {
                maxRound.merge(m.competition() + "|" + m.season(), r, Math::max);
            }
        }
    }

    public SoccerData data() {
        return data;
    }

    // ---------- matches ----------

    /** Matches satisfying the filter, in date order. */
    public List<Match> findMatches(MatchFilter f) {
        return data.matches().stream().filter(matchPredicate(f)).collect(Collectors.toList());
    }

    private Predicate<Match> matchPredicate(MatchFilter f) {
        boolean hasTeam = notBlank(f.team());
        boolean hasOpponent = notBlank(f.opponent());
        return m -> (!hasTeam || sideOf(m, f.team(), f.venue()) != 0)
                && (!hasOpponent || (hasTeam ? opposes(m, f.team(), f.opponent()) : involved(m, f.opponent())))
                && (f.from() == null || !m.date().isBefore(f.from()))
                && (f.to() == null || !m.date().isAfter(f.to()))
                && (!notBlank(f.competition()) || competitionMatches(m, f.competition()))
                && (f.season() == null || m.season() == f.season())
                && (!notBlank(f.stage()) || stageMatches(m, f.stage()));
    }

    private static boolean notBlank(String s) {
        return s != null && !s.isBlank();
    }

    /** Which side (+1 home, -1 away) of the match the named team is on, or 0 if it is not involved. */
    private static int sideOf(Match m, String team, Venue venue) {
        if (!notBlank(team)) {
            return 0;
        }
        if (venue != Venue.AWAY && TeamNames.matches(m.home(), team)) {
            return 1;
        }
        if (venue != Venue.HOME && TeamNames.matches(m.away(), team)) {
            return -1;
        }
        return 0;
    }

    private static boolean involved(Match m, String team) {
        return TeamNames.matches(m.home(), team) || TeamNames.matches(m.away(), team);
    }

    private static boolean opposes(Match m, String team, String opponent) {
        return (TeamNames.matches(m.home(), team) && TeamNames.matches(m.away(), opponent))
                || (TeamNames.matches(m.away(), team) && TeamNames.matches(m.home(), opponent));
    }

    /**
     * Competition query such as "Brasileirão", "Serie A", "Copa do Brasil", "Libertadores" or
     * "Copa Libertadores". Matching is accent-insensitive and substring-based.
     */
    static boolean competitionMatches(Match m, String query) {
        String q = TeamNames.normalise(query).replace("brasileiro", "brasileirao");
        if (q.equals("cup") || q.equals("copa do brasil") || q.equals("brazil cup")) {
            return m.competition().equals(SoccerData.COPA_DO_BRASIL);
        }
        return TeamNames.normalise(m.competition()).contains(q);
    }

    private boolean stageMatches(Match m, String stage) {
        String wanted = stage.trim().toLowerCase(Locale.ROOT);
        if (wanted.equals("final")) {
            if (m.stage() != null && m.stage().equalsIgnoreCase("final")) {
                return true;
            }
            Integer r = roundNumber(m.stage());
            Integer top = maxRound.get(m.competition() + "|" + m.season());
            return r != null && top != null && r.equals(top) && m.competition().equals(SoccerData.COPA_DO_BRASIL);
        }
        return m.stage() != null && m.stage().toLowerCase(Locale.ROOT).contains(wanted);
    }

    private static Integer roundNumber(String stage) {
        if (stage == null || !stage.startsWith("Round ")) {
            return null;
        }
        try {
            return Integer.parseInt(stage.substring(6).trim());
        } catch (NumberFormatException e) {
            return null;
        }
    }

    // ---------- team records ----------

    /** Record of a team over the matches matching the filter (the filter's team must be set). */
    public Record teamRecord(MatchFilter f) {
        if (f.team() == null || f.team().isBlank()) {
            throw new IllegalArgumentException("team is required");
        }
        int played = 0, wins = 0, draws = 0, losses = 0, gf = 0, ga = 0;
        String label = null;
        for (Match m : findMatches(f)) {
            int side = sideOf(m, f.team(), f.venue());
            if (side == 0) {
                continue;
            }
            int scored = side == 1 ? m.homeGoals() : m.awayGoals();
            int conceded = side == 1 ? m.awayGoals() : m.homeGoals();
            Team t = side == 1 ? m.home() : m.away();
            label = label == null ? t.label() : label;
            played++;
            gf += scored;
            ga += conceded;
            if (scored > conceded) {
                wins++;
            } else if (scored == conceded) {
                draws++;
            } else {
                losses++;
            }
        }
        return new Record(label == null ? f.team() : label, played, wins, draws, losses, gf, ga);
    }

    /** All matches between two clubs (either order), with tallies from team A's point of view. */
    public HeadToHead headToHead(String teamA, String teamB, String competition) {
        MatchFilter f = new MatchFilter(teamA, teamB, Venue.ANY, null, null, competition, null, null);
        List<Match> matches = findMatches(f);
        int winsA = 0, draws = 0, winsB = 0, goalsA = 0, goalsB = 0;
        for (Match m : matches) {
            boolean aHome = TeamNames.matches(m.home(), teamA);
            int a = aHome ? m.homeGoals() : m.awayGoals();
            int b = aHome ? m.awayGoals() : m.homeGoals();
            goalsA += a;
            goalsB += b;
            if (a > b) {
                winsA++;
            } else if (a == b) {
                draws++;
            } else {
                winsB++;
            }
        }
        return new HeadToHead(teamA, teamB, matches, winsA, draws, winsB, goalsA, goalsB);
    }

    // ---------- standings ----------

    /** League table for one competition and season, sorted by points, then goal difference, then goals for. */
    public List<StandingRow> standings(String competition, int season) {
        Map<String, int[]> table = new TreeMap<>();
        Map<String, String> labels = new HashMap<>();
        for (Match m : data.matches()) {
            if (!m.competition().equals(competition) || m.season() != season) {
                continue;
            }
            tally(table, labels, m.home(), m.homeGoals(), m.awayGoals());
            tally(table, labels, m.away(), m.awayGoals(), m.homeGoals());
        }
        List<StandingRow> rows = new ArrayList<>();
        for (Map.Entry<String, int[]> e : table.entrySet()) {
            int[] s = e.getValue(); // played, wins, draws, losses, gf, ga
            rows.add(new StandingRow(labels.get(e.getKey()), s[0], s[1], s[2], s[3], s[4], s[5],
                    s[1] * 3 + s[2]));
        }
        rows.sort(Comparator.comparingInt(StandingRow::points).thenComparingInt(StandingRow::goalDifference)
                .thenComparingInt(StandingRow::goalsFor).reversed()
                .thenComparing(StandingRow::team));
        return rows;
    }

    private static void tally(Map<String, int[]> table, Map<String, String> labels, Team team, int gf, int ga) {
        String id = team.key() + "|" + (team.state() == null ? "" : team.state());
        labels.putIfAbsent(id, team.label());
        int[] s = table.computeIfAbsent(id, k -> new int[6]);
        s[0]++;
        s[4] += gf;
        s[5] += ga;
        if (gf > ga) {
            s[1]++;
        } else if (gf == ga) {
            s[2]++;
        } else {
            s[3]++;
        }
    }

    // ---------- aggregate statistics ----------

    /** Aggregate statistics over the filtered matches. */
    public record Statistics(int matches, double averageGoalsPerMatch, double homeWinRate, double drawRate,
                             double awayWinRate, List<Match> biggestWins) {
    }

    public Statistics statistics(MatchFilter f, int topWins) {
        List<Match> matches = findMatches(f);
        int n = matches.size();
        if (n == 0) {
            return new Statistics(0, 0, 0, 0, 0, List.of());
        }
        long goals = 0, homeWins = 0, draws = 0, awayWins = 0;
        for (Match m : matches) {
            goals += m.homeGoals() + m.awayGoals();
            switch (Integer.signum(m.outcome())) {
                case 1 -> homeWins++;
                case 0 -> draws++;
                default -> awayWins++;
            }
        }
        List<Match> biggest = matches.stream()
                .sorted(Comparator.comparingInt((Match m) -> Math.abs(m.homeGoals() - m.awayGoals())).reversed()
                        .thenComparing(Comparator.comparingInt((Match m) -> m.homeGoals() + m.awayGoals()).reversed()))
                .limit(Math.max(0, topWins))
                .toList();
        return new Statistics(n, (double) goals / n, (double) homeWins / n, (double) draws / n,
                (double) awayWins / n, biggest);
    }

    /** Ranking metrics for teams. */
    public enum Metric {
        WINS, WIN_RATE, HOME_WIN_RATE, AWAY_WIN_RATE, GOALS_FOR;

        public static Metric parse(String text) {
            return switch (text.trim().toLowerCase(Locale.ROOT).replace('-', '_')) {
                case "wins" -> WINS;
                case "win_rate", "winrate" -> WIN_RATE;
                case "home_win_rate" -> HOME_WIN_RATE;
                case "away_win_rate" -> AWAY_WIN_RATE;
                case "goals_for", "goals_scored" -> GOALS_FOR;
                default -> throw new IllegalArgumentException(
                        "metric must be one of wins, win_rate, home_win_rate, away_win_rate, goals_for");
            };
        }
    }

    /** Ranks teams by a metric over the filter (venue on the filter is ignored; split by home/away internally). */
    public List<Record> rankTeams(Metric metric, Integer season, String competition, int minMatches, int limit) {
        MatchFilter all = new MatchFilter(null, null, Venue.ANY, null, null, competition, season, null);
        Map<String, Record> totals = new HashMap<>();
        Map<String, Record> homeOnly = new HashMap<>();
        Map<String, Record> awayOnly = new HashMap<>();
        for (Match m : findMatches(all)) {
            accumulate(totals, m.home(), m.homeGoals(), m.awayGoals());
            accumulate(homeOnly, m.home(), m.homeGoals(), m.awayGoals());
            accumulate(totals, m.away(), m.awayGoals(), m.homeGoals());
            accumulate(awayOnly, m.away(), m.awayGoals(), m.homeGoals());
        }
        Map<String, Record> source = switch (metric) {
            case HOME_WIN_RATE -> homeOnly;
            case AWAY_WIN_RATE -> awayOnly;
            default -> totals;
        };
        Comparator<Record> byMetric = switch (metric) {
            case WINS -> Comparator.comparingInt(Record::wins);
            case GOALS_FOR -> Comparator.comparingInt(Record::goalsFor);
            default -> Comparator.comparingDouble(Record::winRate);
        };
        return source.values().stream()
                .filter(r -> r.played() >= minMatches)
                .sorted(byMetric.reversed().thenComparing(Record::team))
                .limit(Math.max(0, limit))
                .toList();
    }

    private static void accumulate(Map<String, Record> map, Team team, int gf, int ga) {
        String id = team.key() + "|" + (team.state() == null ? "" : team.state());
        Record r = map.getOrDefault(id, new Record(team.label(), 0, 0, 0, 0, 0, 0));
        int wins = r.wins() + (gf > ga ? 1 : 0);
        int draws = r.draws() + (gf == ga ? 1 : 0);
        int losses = r.losses() + (gf < ga ? 1 : 0);
        map.put(id, new Record(r.team(), r.played() + 1, wins, draws, losses, r.goalsFor() + gf,
                r.goalsAgainst() + ga));
    }

    // ---------- players ----------

    /** Player search criteria. Null or blank fields mean "no constraint". */
    public record PlayerFilter(String name, String nationality, String club, Player.PositionGroup positionGroup,
                               String position, Integer minOverall, boolean brazilianClubsOnly) {
    }

    public List<Player> findPlayers(PlayerFilter f, int limit) {
        String nameQuery = f.name() == null ? null : TeamNames.normalise(f.name());
        String nationality = f.nationality() == null ? null : TeamNames.normalise(f.nationality());
        String club = f.club() == null ? null : TeamNames.normalise(f.club());
        String position = f.position() == null ? null : f.position().trim().toUpperCase(Locale.ROOT);
        Map<String, Boolean> brazilianClubCache = new HashMap<>();
        return data.players().stream()
                .filter(p -> nameQuery == null || nameQuery.isEmpty()
                        || TeamNames.tokens(TeamNames.normalise(p.name())).containsAll(TeamNames.tokens(nameQuery)))
                .filter(p -> nationality == null || nationality.isEmpty()
                        || (p.nationality() != null && TeamNames.normalise(p.nationality()).equals(nationality)))
                .filter(p -> club == null || club.isEmpty()
                        || TeamNames.clubMatches(TeamNames.normalise(p.club()), club))
                .filter(p -> f.positionGroup() == null || f.positionGroup().contains(p.position()))
                .filter(p -> position == null || position.isEmpty() || position.equals(p.position()))
                .filter(p -> f.minOverall() == null || p.overall() >= f.minOverall())
                .filter(p -> !f.brazilianClubsOnly() || isBrazilianClub(p.club(), brazilianClubCache))
                .sorted(Comparator.comparingInt(Player::overall).reversed().thenComparing(Player::name))
                .limit(Math.max(0, limit))
                .toList();
    }

    /** Club-level summary: players and average overall rating per club, highest average first. */
    public record ClubSummary(String club, int players, double averageOverall) {
    }

    public List<ClubSummary> clubSummary(PlayerFilter f) {
        Map<String, List<Player>> byClub = new TreeMap<>();
        for (Player p : findPlayers(new PlayerFilter(f.name(), f.nationality(), f.club(), f.positionGroup(),
                f.position(), f.minOverall(), f.brazilianClubsOnly()), Integer.MAX_VALUE)) {
            if (!p.club().isEmpty()) {
                byClub.computeIfAbsent(p.club(), k -> new ArrayList<>()).add(p);
            }
        }
        return byClub.entrySet().stream()
                .map(e -> new ClubSummary(e.getKey(), e.getValue().size(),
                        e.getValue().stream().mapToInt(Player::overall).average().orElse(0)))
                .sorted(Comparator.comparingDouble(ClubSummary::averageOverall).reversed()
                        .thenComparing(ClubSummary::club))
                .toList();
    }

    /** True when a FIFA club name contains the name of a club that plays in the Brazilian match data. */
    boolean isBrazilianClub(String club, Map<String, Boolean> cache) {
        if (club == null || club.isBlank()) {
            return false;
        }
        return cache.computeIfAbsent(club, c -> {
            String normalised = TeamNames.normalise(c);
            return data.brazilianClubKeys().stream().anyMatch(k -> TeamNames.clubMatches(normalised, k));
        });
    }
}
