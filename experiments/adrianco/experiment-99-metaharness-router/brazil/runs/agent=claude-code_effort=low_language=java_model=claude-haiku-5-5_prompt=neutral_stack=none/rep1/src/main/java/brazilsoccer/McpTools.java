package brazilsoccer;

import java.time.LocalDate;
import java.time.format.DateTimeParseException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * MCP tool catalogue: JSON schemas for {@code tools/list} and the text-formatting
 * execution path for {@code tools/call}. Business logic lives in {@link Queries}.
 */
public final class McpTools {

    static final int MAX_ROWS = 50;

    private final Dataset data;
    private final Queries queries;

    public McpTools(Dataset data) {
        this.data = data;
        this.queries = new Queries(data);
    }

    /** Descriptors returned by {@code tools/list}. */
    public List<Map<String, Object>> descriptors() {
        List<Map<String, Object>> tools = new ArrayList<>();
        tools.add(tool("search_matches",
                "Find matches by team, opponent, competition, season or date range. Newest first.",
                Json.obj("team", prop("string", "Team name (accents and state suffix optional)"),
                        "opponent", prop("string", "Second team; with team gives head-to-head matches"),
                        "competition", prop("string", "e.g. 'Brasileirão Série A', 'Copa do Brasil', 'Copa Libertadores'"),
                        "season", prop("integer", "Season year"),
                        "from", prop("string", "Start date YYYY-MM-DD"),
                        "to", prop("string", "End date YYYY-MM-DD"),
                        "limit", prop("integer", "Max rows (default 20, max 50)"))));
        tools.add(tool("team_record",
                "Win/draw/loss record and goals for a team, optionally by competition, season and venue.",
                Json.obj("team", prop("string", "Team name"),
                        "competition", prop("string", "Competition filter"),
                        "season", prop("integer", "Season year"),
                        "venue", prop("string", "any | home | away"))));
        tools.add(tool("head_to_head",
                "Head-to-head record between two teams across all matches in the dataset.",
                Json.obj("team", prop("string", "First team"),
                        "opponent", prop("string", "Second team"))));
        tools.add(tool("standings",
                "League table calculated from match results for a competition and season.",
                Json.obj("competition", prop("string", "e.g. 'Brasileirão Série A'"),
                        "season", prop("integer", "Season year")),
                List.of("competition", "season")));
        tools.add(tool("biggest_wins",
                "Matches with the largest winning margin.",
                Json.obj("competition", prop("string", "Optional competition filter"),
                        "limit", prop("integer", "Max rows (default 10)"))));
        tools.add(tool("goal_stats",
                "Average goals per match and home/draw/away result rates.",
                Json.obj("competition", prop("string", "Optional competition filter"),
                        "season", prop("integer", "Optional season year"))));
        tools.add(tool("search_players",
                "Search FIFA player data by name, nationality, club, position or minimum overall rating.",
                Json.obj("name", prop("string", "Name substring"),
                        "nationality", prop("string", "e.g. 'Brazil'"),
                        "club", prop("string", "Club name substring"),
                        "position", prop("string", "e.g. 'ST', 'CDM'"),
                        "min_overall", prop("integer", "Minimum overall rating"),
                        "limit", prop("integer", "Max rows (default 20, max 50)"))));
        tools.add(tool("brazilian_players_by_club",
                "Brazilian-nationality players grouped by Brazilian club with average overall rating.",
                Json.obj()));
        tools.add(tool("dataset_info",
                "Row counts for every loaded data file.",
                Json.obj()));
        return tools;
    }

    /**
     * Runs a tool and returns its human-readable text result.
     *
     * @throws IllegalArgumentException for an unknown tool or invalid arguments
     */
    public String call(String name, Map<String, Object> args) {
        return switch (name) {
            case "search_matches" -> searchMatches(args);
            case "team_record" -> teamRecord(args);
            case "head_to_head" -> headToHead(args);
            case "standings" -> standings(args);
            case "biggest_wins" -> biggestWins(args);
            case "goal_stats" -> goalStats(args);
            case "search_players" -> searchPlayers(args);
            case "brazilian_players_by_club" -> brazilianPlayers();
            case "dataset_info" -> datasetInfo();
            default -> throw new IllegalArgumentException("Unknown tool: " + name);
        };
    }

    // ---- tool implementations -------------------------------------------------------

    private String searchMatches(Map<String, Object> a) {
        int limit = limit(a, 20);
        List<Match> ms = queries.findMatches(str(a, "team"), str(a, "opponent"), str(a, "competition"),
                integer(a, "season"), date(a, "from"), date(a, "to"));
        if (ms.isEmpty()) return "No matches found.";
        StringBuilder sb = new StringBuilder();
        sb.append(ms.size()).append(" matches found");
        if (ms.size() > limit) sb.append(" (showing ").append(limit).append(')');
        sb.append(":\n");
        ms.stream().limit(limit).forEach(m -> sb.append("- ").append(matchLine(m)).append('\n'));
        return sb.toString().stripTrailing();
    }

    private String teamRecord(Map<String, Object> a) {
        String team = required(a, "team");
        Queries.Venue venue = venue(str(a, "venue"));
        TeamRecord r = queries.teamRecord(team, str(a, "competition"), integer(a, "season"), venue);
        if (r.played() == 0) return "No matches found for " + team + ".";
        return String.format(Locale.ROOT,
                "%s record%s:%n- Matches: %d%n- Wins: %d, Draws: %d, Losses: %d%n- Goals For: %d, Goals Against: %d%n- Win rate: %.1f%%",
                r.team(), scopeLabel(a), r.played(), r.wins(), r.draws(), r.losses(),
                r.goalsFor(), r.goalsAgainst(), r.winRate() * 100);
    }

    private String headToHead(Map<String, Object> a) {
        String team = required(a, "team");
        String opponent = required(a, "opponent");
        Queries.HeadToHead h = queries.headToHead(team, opponent);
        if (h.matches().isEmpty()) return "No matches found between " + team + " and " + opponent + ".";
        TeamRecord r = h.record();
        StringBuilder sb = new StringBuilder();
        sb.append(String.format(Locale.ROOT,
                "%s head-to-head (%s's perspective): %d wins, %d draws, %d losses in %d matches (goals %d-%d)%n",
                r.team(), r.team(), r.wins(), r.draws(), r.losses(), r.played(), r.goalsFor(), r.goalsAgainst()));
        h.matches().stream().limit(MAX_ROWS).forEach(m -> sb.append("- ").append(matchLine(m)).append('\n'));
        if (h.matches().size() > MAX_ROWS) sb.append("... ").append(h.matches().size() - MAX_ROWS).append(" more\n");
        return sb.toString().stripTrailing();
    }

    private String standings(Map<String, Object> a) {
        String competition = required(a, "competition");
        int season = requiredInt(a, "season");
        List<TeamRecord> table = queries.standings(competition, season);
        if (table.isEmpty()) return "No matches found for " + competition + " " + season + ".";
        StringBuilder sb = new StringBuilder(competition + " " + season + " standings (calculated from matches):\n");
        int pos = 1;
        for (TeamRecord r : table) {
            sb.append(String.format(Locale.ROOT, "%d. %s - %d pts (%dW, %dD, %dL) GF %d GA %d GD %+d%n",
                    pos++, r.team(), r.points(), r.wins(), r.draws(), r.losses(),
                    r.goalsFor(), r.goalsAgainst(), r.goalDifference()));
        }
        return sb.toString().stripTrailing();
    }

    private String biggestWins(Map<String, Object> a) {
        List<Match> ms = queries.biggestWins(str(a, "competition"), limit(a, 10));
        if (ms.isEmpty()) return "No matches found.";
        StringBuilder sb = new StringBuilder("Biggest wins:\n");
        int i = 1;
        for (Match m : ms) sb.append(i++).append(". ").append(matchLine(m)).append('\n');
        return sb.toString().stripTrailing();
    }

    private String goalStats(Map<String, Object> a) {
        Queries.GoalStats s = queries.goalStats(str(a, "competition"), integer(a, "season"));
        if (s.matches() == 0) return "No matches found.";
        return String.format(Locale.ROOT,
                "Matches: %d%nAverage goals per match: %.2f%nHome win rate: %.1f%%%nDraw rate: %.1f%%%nAway win rate: %.1f%%",
                s.matches(), s.averageGoals(), s.homeWinRate() * 100, s.drawRate() * 100, s.awayWinRate() * 100);
    }

    private String searchPlayers(Map<String, Object> a) {
        int limit = limit(a, 20);
        List<Player> ps = queries.searchPlayers(str(a, "name"), str(a, "nationality"), str(a, "club"),
                str(a, "position"), integer(a, "min_overall"), limit);
        if (ps.isEmpty()) return "No players found.";
        StringBuilder sb = new StringBuilder();
        for (Player p : ps) {
            sb.append(String.format(Locale.ROOT, "- %s - Overall: %d, Potential: %d, Position: %s, Club: %s, Nationality: %s, Age: %d%n",
                    p.name(), p.overall(), p.potential(), p.position(), p.club(), p.nationality(), p.age()));
        }
        return sb.toString().stripTrailing();
    }

    private String brazilianPlayers() {
        List<Queries.PlayerSummary> rows = queries.brazilianPlayersByClub();
        if (rows.isEmpty()) return "No Brazilian players found at Brazilian clubs.";
        StringBuilder sb = new StringBuilder("Brazilian players at Brazilian clubs:\n");
        for (var r : rows) {
            sb.append(String.format(Locale.ROOT, "- %s: %d players (avg overall %.0f)%n", r.club(), r.players(), r.averageOverall()));
        }
        return sb.toString().stripTrailing();
    }

    private String datasetInfo() {
        StringBuilder sb = new StringBuilder("Loaded data:\n");
        data.sourceCounts().forEach((file, n) -> sb.append("- ").append(file).append(": ").append(n).append(" rows\n"));
        sb.append("Total matches (de-duplicated): ").append(data.matches().size()).append('\n');
        sb.append("Total players: ").append(data.players().size());
        return sb.toString();
    }

    // ---- formatting and argument helpers --------------------------------------------

    private static String matchLine(Match m) {
        String round = m.round() == null ? "" : ", " + m.round();
        return String.format(Locale.ROOT, "%s: %s %d-%d %s (%s%s)",
                m.date(), m.homeDisplay(), m.homeGoals(), m.awayGoals(), m.awayDisplay(), m.competition(), round);
    }

    private static String scopeLabel(Map<String, Object> a) {
        StringBuilder sb = new StringBuilder();
        if (str(a, "competition") != null) sb.append(" in ").append(str(a, "competition"));
        if (integer(a, "season") != null) sb.append(" ").append(integer(a, "season"));
        if (str(a, "venue") != null) sb.append(" (").append(str(a, "venue").toLowerCase(Locale.ROOT)).append(" games)");
        return sb.toString();
    }

    private static Map<String, Object> tool(String name, String description, Map<String, Object> props, List<String> required) {
        Map<String, Object> schema = Json.obj("type", "object", "properties", props);
        if (!required.isEmpty()) schema.put("required", required);
        return Json.obj("name", name, "description", description, "inputSchema", schema);
    }

    private static Map<String, Object> tool(String name, String description, Map<String, Object> props) {
        return tool(name, description, props, List.of());
    }

    private static Map<String, Object> prop(String type, String description) {
        return Json.obj("type", type, "description", description);
    }

    static String str(Map<String, Object> a, String key) {
        Object v = a.get(key);
        if (v == null) return null;
        String s = v.toString().trim();
        return s.isEmpty() ? null : s;
    }

    static String required(Map<String, Object> a, String key) {
        String s = str(a, key);
        if (s == null) throw new IllegalArgumentException("Missing required argument: " + key);
        return s;
    }

    static Integer integer(Map<String, Object> a, String key) {
        Object v = a.get(key);
        if (v == null || v.toString().isBlank()) return null;
        if (v instanceof Number n) return n.intValue();
        try {
            return Integer.parseInt(v.toString().trim());
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException("Argument " + key + " must be an integer");
        }
    }

    private static int requiredInt(Map<String, Object> a, String key) {
        Integer v = integer(a, key);
        if (v == null) throw new IllegalArgumentException("Missing required argument: " + key);
        return v;
    }

    static LocalDate date(Map<String, Object> a, String key) {
        String s = str(a, key);
        if (s == null) return null;
        try {
            return LocalDate.parse(s);
        } catch (DateTimeParseException e) {
            throw new IllegalArgumentException("Argument " + key + " must be a date in YYYY-MM-DD format");
        }
    }

    private static int limit(Map<String, Object> a, int dflt) {
        Integer n = integer(a, "limit");
        if (n == null) return dflt;
        if (n < 1) throw new IllegalArgumentException("limit must be at least 1");
        return Math.min(n, MAX_ROWS);
    }

    private static Queries.Venue venue(String s) {
        if (s == null) return Queries.Venue.ANY;
        return switch (s.toLowerCase(Locale.ROOT)) {
            case "any" -> Queries.Venue.ANY;
            case "home" -> Queries.Venue.HOME;
            case "away" -> Queries.Venue.AWAY;
            default -> throw new IllegalArgumentException("venue must be any, home or away");
        };
    }
}
