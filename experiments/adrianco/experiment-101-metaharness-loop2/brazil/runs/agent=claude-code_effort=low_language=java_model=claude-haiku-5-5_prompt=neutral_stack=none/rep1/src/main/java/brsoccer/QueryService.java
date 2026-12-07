package brsoccer;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** Answers match, team, standings, league and player questions from a loaded {@link Repository}. */
public final class QueryService {

    private static final Map<String, Set<String>> POSITION_GROUPS = Map.of(
            "forward", Set.of("ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"),
            "midfielder", Set.of("CM", "CDM", "CAM", "LM", "RM", "LCM", "RCM", "LDM", "RDM", "LAM", "RAM"),
            "defender", Set.of("CB", "LB", "RB", "LWB", "RWB", "LCB", "RCB"),
            "goalkeeper", Set.of("GK"));

    private final Repository repo;

    public QueryService(Repository repo) {
        this.repo = repo;
    }

    /** Which way a team filter applies: either side, home only, or away only. */
    public enum Venue {
        ANY, HOME, AWAY;

        public static Venue parse(String input) {
            if (input == null) {
                return ANY;
            }
            return switch (input.trim().toLowerCase(Locale.ROOT)) {
                case "", "any", "either" -> ANY;
                case "home" -> HOME;
                case "away" -> AWAY;
                default -> throw new IllegalArgumentException("venue must be home, away or any");
            };
        }
    }

    /** All fields are optional; null means "do not filter on this". */
    public record MatchFilter(String teamKey, String opponentKey, Competition competition, Integer season,
                              LocalDate from, LocalDate to, Venue venue, boolean finalsOnly) {
        public static MatchFilter any() {
            return new MatchFilter(null, null, null, null, null, null, Venue.ANY, false);
        }
    }

    public record TeamStats(String teamKey, int played, int wins, int draws, int losses, int goalsFor, int goalsAgainst) {
        public double winRate() {
            return played == 0 ? 0.0 : wins * 100.0 / played;
        }
    }

    public record HeadToHead(String keyA, String keyB, int total, int winsA, int draws, int winsB,
                             int goalsA, int goalsB, List<Match> matches) {
    }

    public record StandingRow(String teamKey, int played, int wins, int draws, int losses,
                              int goalsFor, int goalsAgainst, int points) {
        public int goalDifference() {
            return goalsFor - goalsAgainst;
        }
    }

    public record LeagueStats(int matches, double goalsPerMatch, double homeWinPct, double drawPct,
                              double awayWinPct, List<Match> biggestWins) {
    }

    /** Null-valued fields are ignored. {@code position} accepts a code (ST) or a group (forward). */
    public record PlayerFilter(String name, String nationality, String club, String position, Integer minOverall) {
    }

    public boolean knowsTeam(String key) {
        return repo.teamKeys().contains(key);
    }

    /** Closest known team keys (edit distance, then substring), for "did you mean" messages. */
    public List<String> similarTeams(String input, int max) {
        String folded = Teams.key(input);
        List<String> ranked = new ArrayList<>(repo.teamKeys());
        ranked.sort(Comparator.comparingInt((String k) -> rank(folded, k)).thenComparing(k -> k));
        List<String> out = new ArrayList<>();
        for (String key : ranked) {
            if (out.size() == max || rank(folded, key) > Math.max(2, folded.length() / 3)) {
                break;
            }
            out.add(key);
        }
        return out;
    }

    /** Edit distance, or 0 when one name contains the other, so substrings rank first. */
    private static int rank(String a, String b) {
        if (a.isEmpty()) {
            return Integer.MAX_VALUE;
        }
        if (b.contains(a) || a.contains(b)) {
            return 0;
        }
        return levenshtein(a, b);
    }

    private static int levenshtein(String a, String b) {
        int[] prev = new int[b.length() + 1];
        int[] cur = new int[b.length() + 1];
        for (int j = 0; j <= b.length(); j++) {
            prev[j] = j;
        }
        for (int i = 1; i <= a.length(); i++) {
            cur[0] = i;
            for (int j = 1; j <= b.length(); j++) {
                int cost = a.charAt(i - 1) == b.charAt(j - 1) ? 0 : 1;
                cur[j] = Math.min(Math.min(cur[j - 1] + 1, prev[j] + 1), prev[j - 1] + cost);
            }
            int[] t = prev;
            prev = cur;
            cur = t;
        }
        return prev[b.length()];
    }

    /** Matching fixtures, most recent first. */
    public List<Match> matches(MatchFilter f) {
        List<Match> out = new ArrayList<>();
        for (Match m : repo.matches()) {
            if (accepts(m, f)) {
                out.add(m);
            }
        }
        out.sort(Comparator.comparing(Match::date).reversed());
        return out;
    }

    public TeamStats teamStats(String teamKey, Integer season, Competition competition, Venue venue) {
        MatchFilter f = new MatchFilter(teamKey, null, competition, season, null, null, venue, false);
        int w = 0, d = 0, l = 0, gf = 0, ga = 0;
        List<Match> ms = matches(f);
        for (Match m : ms) {
            char r = m.resultFor(teamKey);
            w += r == 'W' ? 1 : 0;
            d += r == 'D' ? 1 : 0;
            l += r == 'L' ? 1 : 0;
            gf += m.goalsFor(teamKey);
            ga += m.goalsAgainst(teamKey);
        }
        return new TeamStats(teamKey, ms.size(), w, d, l, gf, ga);
    }

    public HeadToHead headToHead(String keyA, String keyB, Competition competition) {
        MatchFilter f = new MatchFilter(keyA, keyB, competition, null, null, null, Venue.ANY, false);
        List<Match> ms = matches(f);
        int winsA = 0, draws = 0, winsB = 0, goalsA = 0, goalsB = 0;
        for (Match m : ms) {
            goalsA += m.goalsFor(keyA);
            goalsB += m.goalsAgainst(keyA);
            char r = m.resultFor(keyA);
            winsA += r == 'W' ? 1 : 0;
            draws += r == 'D' ? 1 : 0;
            winsB += r == 'L' ? 1 : 0;
        }
        return new HeadToHead(keyA, keyB, ms.size(), winsA, draws, winsB, goalsA, goalsB, ms);
    }

    /** League table for one season, ordered by points, then wins, goal difference and goals for. */
    public List<StandingRow> standings(Competition competition, int season) {
        if (!competition.isLeague()) {
            throw new IllegalArgumentException(competition.label() + " is not a league competition");
        }
        Map<String, int[]> table = new HashMap<>();
        for (Match m : repo.matches()) {
            if (m.competition() != competition || m.season() != season) {
                continue;
            }
            tally(table, m.homeKey(), m.homeGoals(), m.awayGoals());
            tally(table, m.awayKey(), m.awayGoals(), m.homeGoals());
        }
        List<StandingRow> rows = new ArrayList<>();
        for (Map.Entry<String, int[]> e : table.entrySet()) {
            int[] t = e.getValue();
            // t: played, wins, draws, losses, goalsFor, goalsAgainst
            rows.add(new StandingRow(e.getKey(), t[0], t[1], t[2], t[3], t[4], t[5], 3 * t[1] + t[2]));
        }
        rows.sort(Comparator.comparingInt(StandingRow::points).reversed()
                .thenComparing(Comparator.comparingInt(StandingRow::wins).reversed())
                .thenComparing(Comparator.comparingInt(StandingRow::goalDifference).reversed())
                .thenComparing(Comparator.comparingInt(StandingRow::goalsFor).reversed())
                .thenComparing(StandingRow::teamKey));
        return rows;
    }

    public LeagueStats leagueStats(Competition competition, Integer season) {
        List<Match> ms = matches(new MatchFilter(null, null, competition, season, null, null, Venue.ANY, false));
        int goals = 0, homeWins = 0, draws = 0, awayWins = 0;
        for (Match m : ms) {
            goals += m.homeGoals() + m.awayGoals();
            homeWins += m.homeGoals() > m.awayGoals() ? 1 : 0;
            draws += m.homeGoals() == m.awayGoals() ? 1 : 0;
            awayWins += m.homeGoals() < m.awayGoals() ? 1 : 0;
        }
        int n = ms.size();
        List<Match> biggest = new ArrayList<>(ms);
        biggest.sort(Comparator.comparingInt((Match m) -> Math.abs(m.homeGoals() - m.awayGoals())).reversed()
                .thenComparing(Match::date, Comparator.reverseOrder()));
        return new LeagueStats(n,
                n == 0 ? 0.0 : (double) goals / n,
                pct(homeWins, n), pct(draws, n), pct(awayWins, n),
                List.copyOf(biggest.subList(0, Math.min(5, biggest.size()))));
    }

    /** Players matching every supplied filter, highest overall rating first. */
    public List<Player> players(PlayerFilter f) {
        String name = f.name() == null ? null : " " + Teams.fold(f.name()) + " ";
        String club = f.club() == null ? null : " " + Teams.fold(f.club()) + " ";
        String nationality = f.nationality() == null ? null : Teams.fold(f.nationality());
        Set<String> positions = positionCodes(f.position());
        List<Player> out = new ArrayList<>();
        for (Player p : repo.players()) {
            if (name != null && !(" " + Teams.fold(p.name()) + " ").contains(name)) {
                continue;
            }
            if (club != null && !(" " + Teams.fold(p.club()) + " ").contains(club)) {
                continue;
            }
            if (nationality != null && !Teams.fold(p.nationality()).equals(nationality)) {
                continue;
            }
            if (positions != null && !positions.contains(p.position().toUpperCase(Locale.ROOT))) {
                continue;
            }
            if (f.minOverall() != null && p.overall() < f.minOverall()) {
                continue;
            }
            out.add(p);
        }
        out.sort(Comparator.comparingInt(Player::overall).reversed().thenComparing(Player::name));
        return out;
    }

    private static boolean accepts(Match m, MatchFilter f) {
        if (f.competition() != null && m.competition() != f.competition()) {
            return false;
        }
        if (f.season() != null && m.season() != f.season()) {
            return false;
        }
        if (f.from() != null && m.date().isBefore(f.from())) {
            return false;
        }
        if (f.to() != null && m.date().isAfter(f.to())) {
            return false;
        }
        if (f.finalsOnly() && !m.finalMatch()) {
            return false;
        }
        if (f.teamKey() != null) {
            if (!m.involves(f.teamKey())) {
                return false;
            }
            if (f.venue() == Venue.HOME && !m.isHome(f.teamKey())) {
                return false;
            }
            if (f.venue() == Venue.AWAY && m.isHome(f.teamKey())) {
                return false;
            }
        }
        return f.opponentKey() == null || m.involves(f.opponentKey());
    }

    private static void tally(Map<String, int[]> table, String key, int gf, int ga) {
        int[] t = table.computeIfAbsent(key, k -> new int[6]);
        t[0]++;
        if (gf > ga) {
            t[1]++;
        } else if (gf == ga) {
            t[2]++;
        } else {
            t[3]++;
        }
        t[4] += gf;
        t[5] += ga;
    }

    private static Set<String> positionCodes(String position) {
        if (position == null) {
            return null;
        }
        String folded = Teams.fold(position);
        String group = folded.endsWith("s") ? folded.substring(0, folded.length() - 1) : folded;
        if (POSITION_GROUPS.containsKey(group)) {
            return POSITION_GROUPS.get(group);
        }
        return Set.of(position.trim().toUpperCase(Locale.ROOT));
    }

    private static double pct(int part, int whole) {
        return whole == 0 ? 0.0 : part * 100.0 / whole;
    }
}
