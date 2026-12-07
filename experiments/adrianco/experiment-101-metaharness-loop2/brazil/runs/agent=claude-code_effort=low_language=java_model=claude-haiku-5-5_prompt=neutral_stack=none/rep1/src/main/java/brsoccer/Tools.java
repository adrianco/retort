package brsoccer;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * MCP tool catalogue: JSON schemas for each tool plus argument validation and text formatting
 * of results for the LLM.
 */
public final class Tools {

    private static final int DEFAULT_LIMIT = 20;
    private static final int MAX_LIMIT = 100;

    private final QueryService query;

    public Tools(QueryService query) {
        this.query = query;
    }

    public boolean has(String name) {
        return switch (name) {
            case "search_matches", "team_stats", "head_to_head", "standings", "league_stats", "search_players" -> true;
            default -> false;
        };
    }

    /** Tool descriptors in MCP {@code tools/list} format. */
    public List<Map<String, Object>> definitions() {
        List<Map<String, Object>> defs = new ArrayList<>();
        defs.add(tool("search_matches",
                "Find matches in the Brazilian football datasets (Brasileirão Serie A/B/C 2003-2023, Copa do Brasil, "
                        + "Copa Libertadores). Filter by team (home, away or either), opponent, competition, season, "
                        + "date range, or finals only. Returns most recent first.",
                props(
                        prop("team", "string", "Team name, e.g. Flamengo, Palmeiras-SP, Sao Paulo"),
                        prop("opponent", "string", "Second team; with team gives head-to-head fixtures"),
                        prop("venue", "string", "home, away or any (default any); applies to team"),
                        prop("competition", "string", "brasileirao, serie_b, serie_c, copa_do_brasil or libertadores"),
                        prop("season", "integer", "Season year, e.g. 2019"),
                        prop("from", "string", "Earliest date, YYYY-MM-DD or DD/MM/YYYY"),
                        prop("to", "string", "Latest date, YYYY-MM-DD or DD/MM/YYYY"),
                        prop("finals_only", "boolean", "Only finals (Copa do Brasil and Libertadores)"),
                        prop("limit", "integer", "Maximum matches to list (1-100, default 20)")),
                List.of()));
        defs.add(tool("team_stats",
                "Win/draw/loss record, goals and win rate for one team, optionally filtered by season, competition "
                        + "and venue.",
                props(
                        prop("team", "string", "Team name"),
                        prop("season", "integer", "Season year"),
                        prop("competition", "string", "Competition code"),
                        prop("venue", "string", "home, away or any (default any)")),
                List.of("team")));
        defs.add(tool("head_to_head",
                "Head-to-head record between two teams in the dataset, with the most recent meetings.",
                props(
                        prop("team_a", "string", "First team"),
                        prop("team_b", "string", "Second team"),
                        prop("competition", "string", "Optional competition code"),
                        prop("limit", "integer", "Recent meetings to list (1-100, default 20)")),
                List.of("team_a", "team_b")));
        defs.add(tool("standings",
                "Calculated league table for a Brasileirão season (points 3/1/0, then wins, goal difference, goals for).",
                props(
                        prop("season", "integer", "Season year, e.g. 2019"),
                        prop("competition", "string", "brasileirao (default), serie_b or serie_c")),
                List.of("season")));
        defs.add(tool("league_stats",
                "Aggregate statistics for a competition: matches, goals per match, home/draw/away percentages and "
                        + "the biggest wins.",
                props(
                        prop("competition", "string", "Competition code"),
                        prop("season", "integer", "Optional season year")),
                List.of("competition")));
        defs.add(tool("search_players",
                "Search the FIFA player dataset by name, nationality, club, position or minimum overall rating. "
                        + "Position accepts a code (ST, CM, GK) or a group (forward, midfielder, defender, goalkeeper). "
                        + "Sorted by overall rating.",
                props(
                        prop("name", "string", "Part of the player name"),
                        prop("nationality", "string", "Nationality, e.g. Brazil"),
                        prop("club", "string", "Club name or part of it, e.g. Flamengo"),
                        prop("position", "string", "Position code or group"),
                        prop("min_overall", "integer", "Minimum overall rating"),
                        prop("limit", "integer", "Maximum players to list (1-100, default 20)")),
                List.of()));
        return defs;
    }

    /** Runs a tool and returns its human-readable text. Invalid arguments raise IllegalArgumentException. */
    public String call(String name, Map<String, Object> args) {
        return switch (name) {
            case "search_matches" -> searchMatches(args);
            case "team_stats" -> teamStats(args);
            case "head_to_head" -> headToHead(args);
            case "standings" -> standings(args);
            case "league_stats" -> leagueStats(args);
            case "search_players" -> searchPlayers(args);
            default -> throw new IllegalArgumentException("Unknown tool '" + name + "'");
        };
    }

    private String searchMatches(Map<String, Object> a) {
        String team = optString(a, "team");
        String opponent = optString(a, "opponent");
        String teamKey = team == null ? null : teamKey(team);
        String oppKey = opponent == null ? null : teamKey(opponent);
        QueryService.Venue venue = QueryService.Venue.parse(optString(a, "venue"));
        Competition comp = optCompetition(a, "competition");
        QueryService.MatchFilter f = new QueryService.MatchFilter(teamKey, oppKey, comp,
                optInt(a, "season"), optDate(a, "from"), optDate(a, "to"), venue,
                Boolean.TRUE.equals(optBool(a, "finals_only")));
        List<Match> all = query.matches(f);
        if (all.isEmpty()) {
            return "No matches found for the given criteria.";
        }
        List<Match> shown = all.subList(0, Math.min(limit(a, DEFAULT_LIMIT), all.size()));
        StringBuilder sb = new StringBuilder();
        String title = teamKey == null ? "Matches" : Teams.display(teamKey)
                + (oppKey == null ? "" : " vs " + Teams.display(oppKey));
        sb.append(title).append(": ").append(all.size()).append(" matches found");
        if (shown.size() < all.size()) {
            sb.append(" (showing ").append(shown.size()).append(')');
        }
        sb.append('\n');
        for (Match m : shown) {
            sb.append("- ").append(line(m)).append('\n');
        }
        if (oppKey != null && teamKey != null) {
            QueryService.HeadToHead h = query.headToHead(teamKey, oppKey, comp);
            sb.append("\nHead-to-head in dataset: ").append(Teams.display(teamKey)).append(' ').append(h.winsA())
                    .append(" wins, ").append(Teams.display(oppKey)).append(' ').append(h.winsB())
                    .append(" wins, ").append(h.draws()).append(" draws");
        }
        return sb.toString().stripTrailing();
    }

    private String teamStats(Map<String, Object> a) {
        String key = teamKey(reqString(a, "team"));
        QueryService.TeamStats s = query.teamStats(key, optInt(a, "season"),
                optCompetition(a, "competition"), QueryService.Venue.parse(optString(a, "venue")));
        if (s.played() == 0) {
            return "No matches found for " + Teams.display(key) + " with those criteria.";
        }
        return String.format(Locale.ROOT,
                "%s record: %d matches, %dW %dD %dL, goals for %d, goals against %d, win rate %.1f%%",
                Teams.display(key), s.played(), s.wins(), s.draws(), s.losses(),
                s.goalsFor(), s.goalsAgainst(), s.winRate());
    }

    private String headToHead(Map<String, Object> a) {
        String keyA = teamKey(reqString(a, "team_a"));
        String keyB = teamKey(reqString(a, "team_b"));
        QueryService.HeadToHead h = query.headToHead(keyA, keyB, optCompetition(a, "competition"));
        if (h.total() == 0) {
            return "No matches between " + Teams.display(keyA) + " and " + Teams.display(keyB) + " in the dataset.";
        }
        StringBuilder sb = new StringBuilder();
        sb.append(Teams.display(keyA)).append(" vs ").append(Teams.display(keyB)).append(": ")
                .append(h.total()).append(" matches\n");
        sb.append("Head-to-head in dataset: ").append(Teams.display(keyA)).append(' ').append(h.winsA())
                .append(" wins, ").append(Teams.display(keyB)).append(' ').append(h.winsB())
                .append(" wins, ").append(h.draws()).append(" draws (goals ")
                .append(h.goalsA()).append('-').append(h.goalsB()).append(")\n");
        for (Match m : h.matches().subList(0, Math.min(limit(a, DEFAULT_LIMIT), h.matches().size()))) {
            sb.append("- ").append(line(m)).append('\n');
        }
        return sb.toString().stripTrailing();
    }

    private String standings(Map<String, Object> a) {
        Competition c = optCompetition(a, "competition");
        if (c == null) {
            c = Competition.BRASILEIRAO;
        }
        int season = reqInt(a, "season");
        List<QueryService.StandingRow> rows = query.standings(c, season);
        if (rows.isEmpty()) {
            return "No " + c.label() + " data for season " + season + ".";
        }
        StringBuilder sb = new StringBuilder(c.label()).append(' ').append(season)
                .append(" standings (calculated from matches):\n");
        int pos = 1;
        for (QueryService.StandingRow r : rows) {
            sb.append(pos++).append(". ").append(Teams.display(r.teamKey())).append(" - ").append(r.points())
                    .append(" pts (").append(r.wins()).append("W, ").append(r.draws()).append("D, ")
                    .append(r.losses()).append("L; GF ").append(r.goalsFor()).append(", GA ")
                    .append(r.goalsAgainst()).append(", GD ").append(signed(r.goalDifference())).append(")\n");
        }
        return sb.toString().stripTrailing();
    }

    private String leagueStats(Map<String, Object> a) {
        Competition c = Competition.parse(reqString(a, "competition"));
        Integer season = optInt(a, "season");
        QueryService.LeagueStats s = query.leagueStats(c, season);
        if (s.matches() == 0) {
            return "No matches for " + c.label() + (season == null ? "" : " in " + season) + ".";
        }
        StringBuilder sb = new StringBuilder(c.label());
        if (season != null) {
            sb.append(' ').append(season);
        }
        sb.append(String.format(Locale.ROOT,
                ": %d matches, average goals per match %.2f, home win rate %.1f%%, draw rate %.1f%%, away win rate %.1f%%",
                s.matches(), s.goalsPerMatch(), s.homeWinPct(), s.drawPct(), s.awayWinPct()));
        sb.append("\nBiggest wins:\n");
        for (Match m : s.biggestWins()) {
            sb.append("- ").append(line(m)).append('\n');
        }
        return sb.toString().stripTrailing();
    }

    private String searchPlayers(Map<String, Object> a) {
        Integer minOverall = optInt(a, "min_overall");
        QueryService.PlayerFilter f = new QueryService.PlayerFilter(
                optString(a, "name"), optString(a, "nationality"), optString(a, "club"),
                optString(a, "position"), minOverall);
        List<Player> all = query.players(f);
        if (all.isEmpty()) {
            return "No players found for the given criteria.";
        }
        List<Player> shown = all.subList(0, Math.min(limit(a, DEFAULT_LIMIT), all.size()));
        StringBuilder sb = new StringBuilder().append(all.size()).append(" players found");
        if (shown.size() < all.size()) {
            sb.append(" (showing ").append(shown.size()).append(')');
        }
        sb.append(":\n");
        int i = 1;
        for (Player p : shown) {
            sb.append(i++).append(". ").append(p.name()).append(" - Overall: ").append(p.overall())
                    .append(", Position: ").append(p.position())
                    .append(", Club: ").append(p.club().isEmpty() ? "none" : p.club())
                    .append(", Nationality: ").append(p.nationality())
                    .append(", Age: ").append(p.age()).append('\n');
        }
        return sb.toString().stripTrailing();
    }

    private String teamKey(String raw) {
        String key = Teams.key(raw);
        if (!query.knowsTeam(key)) {
            List<String> similar = query.similarTeams(raw, 5);
            String hint = similar.isEmpty() ? "" : " Similar names: "
                    + String.join(", ", similar.stream().map(Teams::display).toList());
            throw new IllegalArgumentException("Unknown team '" + raw + "'." + hint);
        }
        return key;
    }

    private static String line(Match m) {
        StringBuilder sb = new StringBuilder();
        sb.append(Dates.format(m.date())).append(": ")
                .append(Teams.display(m.homeKey())).append(' ').append(m.homeGoals()).append('-')
                .append(m.awayGoals()).append(' ').append(Teams.display(m.awayKey()))
                .append(" (").append(m.competition().label());
        boolean labelIsFinal = m.round().equalsIgnoreCase("final");
        if (!m.round().isEmpty() && !labelIsFinal) {
            sb.append(", ").append(m.round());
        }
        if (m.finalMatch()) {
            sb.append(", final");
        }
        return sb.append(')').toString();
    }

    private static String signed(int v) {
        return v > 0 ? "+" + v : String.valueOf(v);
    }

    // ---- JSON schema and argument helpers -------------------------------------------------

    private static Map<String, Object> tool(String name, String description, Map<String, Object> properties,
                                            List<String> required) {
        Map<String, Object> schema = new LinkedHashMap<>();
        schema.put("type", "object");
        schema.put("properties", properties);
        schema.put("required", required);
        Map<String, Object> tool = new LinkedHashMap<>();
        tool.put("name", name);
        tool.put("description", description);
        tool.put("inputSchema", schema);
        return tool;
    }

    private static Map<String, Object> props(Map.Entry<String, Map<String, Object>>... entries) {
        Map<String, Object> m = new LinkedHashMap<>();
        for (Map.Entry<String, Map<String, Object>> e : entries) {
            m.put(e.getKey(), e.getValue());
        }
        return m;
    }

    private static Map.Entry<String, Map<String, Object>> prop(String name, String type, String description) {
        Map<String, Object> p = new LinkedHashMap<>();
        p.put("type", type);
        p.put("description", description);
        return Map.entry(name, p);
    }

    private static String optString(Map<String, Object> a, String name) {
        Object v = a.get(name);
        if (v == null) {
            return null;
        }
        if (!(v instanceof String s)) {
            throw new IllegalArgumentException("'" + name + "' must be a string");
        }
        return s.isBlank() ? null : s.trim();
    }

    private static String reqString(Map<String, Object> a, String name) {
        String s = optString(a, name);
        if (s == null) {
            throw new IllegalArgumentException("Missing required argument '" + name + "'");
        }
        return s;
    }

    private static Integer optInt(Map<String, Object> a, String name) {
        Object v = a.get(name);
        if (v == null) {
            return null;
        }
        if (v instanceof Long l && l >= Integer.MIN_VALUE && l <= Integer.MAX_VALUE) {
            return l.intValue();
        }
        if (v instanceof String s && s.trim().matches("-?\\d{1,9}")) {
            return Integer.parseInt(s.trim());
        }
        throw new IllegalArgumentException("'" + name + "' must be an integer");
    }

    private static int reqInt(Map<String, Object> a, String name) {
        Integer v = optInt(a, name);
        if (v == null) {
            throw new IllegalArgumentException("Missing required argument '" + name + "'");
        }
        return v;
    }

    private static Boolean optBool(Map<String, Object> a, String name) {
        Object v = a.get(name);
        if (v == null) {
            return null;
        }
        if (v instanceof Boolean b) {
            return b;
        }
        throw new IllegalArgumentException("'" + name + "' must be true or false");
    }

    private static LocalDate optDate(Map<String, Object> a, String name) {
        String s = optString(a, name);
        return s == null ? null : Dates.parse(s);
    }

    private static Competition optCompetition(Map<String, Object> a, String name) {
        String s = optString(a, name);
        return s == null ? null : Competition.parse(s);
    }

    private static int limit(Map<String, Object> a, int fallback) {
        Integer v = optInt(a, "limit");
        if (v == null) {
            return fallback;
        }
        if (v < 1 || v > MAX_LIMIT) {
            throw new IllegalArgumentException("'limit' must be between 1 and " + MAX_LIMIT);
        }
        return v;
    }
}
