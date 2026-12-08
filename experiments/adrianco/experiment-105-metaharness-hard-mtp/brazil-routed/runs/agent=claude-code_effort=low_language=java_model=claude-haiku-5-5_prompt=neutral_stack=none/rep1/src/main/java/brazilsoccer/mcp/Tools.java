package brazilsoccer.mcp;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * MCP tool catalogue: JSON schemas, argument validation, and text formatting of answers.
 * Each tool returns plain text shaped like the answer formats in the specification.
 */
public final class Tools {

    static final int DEFAULT_LIMIT = 20;
    static final int MAX_LIMIT = 200;
    static final int MIN_SEASON = 1900;
    static final int MAX_SEASON = 2100;

    private final SoccerQueries queries;

    public Tools(SoccerQueries queries) {
        this.queries = queries;
    }

    // ---------- catalogue ----------

    /** Tool descriptors for {@code tools/list}. */
    public List<Map<String, Object>> definitions() {
        List<Map<String, Object>> defs = new ArrayList<>();
        defs.add(tool("search_matches",
                "Find matches by team (home, away or either), opponent, date range, competition, season, or stage. "
                        + "Use stage=\"final\" for finals (e.g. Copa do Brasil finals).",
                props()
                        .add("team", str("Team name, e.g. \"Flamengo\" or \"Palmeiras-SP\""))
                        .add("opponent", str("Second team; with team, returns head-to-head matches"))
                        .add("venue", enumStr("home, away or any (default any); applies to team", "any", "home", "away"))
                        .add("date_from", str("Inclusive start date, YYYY-MM-DD or DD/MM/YYYY"))
                        .add("date_to", str("Inclusive end date, YYYY-MM-DD or DD/MM/YYYY"))
                        .add("competition", str("e.g. \"Brasileirão\", \"Serie A\", \"Copa do Brasil\", \"Libertadores\""))
                        .add("season", num("Season year, e.g. 2023"))
                        .add("stage", str("Stage or round text, e.g. \"final\", \"group stage\", \"Round 22\""))
                        .add("limit", num("Maximum matches to list (default 20, max 200)")),
                List.of()));
        defs.add(tool("team_record",
                "Win/draw/loss record and goals for and against for a team, optionally by season, competition and venue.",
                props()
                        .add("team", str("Team name"))
                        .add("season", num("Season year"))
                        .add("competition", str("Competition filter"))
                        .add("venue", enumStr("home, away or any (default any)", "any", "home", "away"))
                        .add("date_from", str("Inclusive start date"))
                        .add("date_to", str("Inclusive end date")),
                List.of("team")));
        defs.add(tool("head_to_head",
                "Head-to-head record between two teams across the dataset, with every meeting listed.",
                props()
                        .add("team_a", str("First team"))
                        .add("team_b", str("Second team"))
                        .add("competition", str("Optional competition filter"))
                        .add("limit", num("Maximum meetings to list (default 20, max 200)")),
                List.of("team_a", "team_b")));
        defs.add(tool("standings",
                "League table for a season, calculated from match results (3 points for a win, 1 for a draw).",
                props()
                        .add("season", num("Season year"))
                        .add("competition", str("Competition, default \"Brasileirão Serie A\"")),
                List.of("season")));
        defs.add(tool("match_statistics",
                "Aggregate statistics: average goals per match, home/draw/away result rates, and the biggest wins.",
                props()
                        .add("team", str("Optional team filter"))
                        .add("season", num("Optional season"))
                        .add("competition", str("Optional competition"))
                        .add("venue", enumStr("home, away or any (default any); applies to team", "any", "home", "away"))
                        .add("date_from", str("Inclusive start date"))
                        .add("date_to", str("Inclusive end date"))
                        .add("top_wins", num("How many biggest wins to list (default 5, max 50)")),
                List.of()));
        defs.add(tool("rank_teams",
                "Rank teams by wins, win rate, home or away win rate, or goals scored.",
                props()
                        .add("metric", enumStr("wins, win_rate, home_win_rate, away_win_rate or goals_for",
                                "wins", "win_rate", "home_win_rate", "away_win_rate", "goals_for"))
                        .add("season", num("Optional season"))
                        .add("competition", str("Optional competition"))
                        .add("min_matches", num("Minimum matches played to qualify (default 10)"))
                        .add("limit", num("How many teams to list (default 10, max 200)")),
                List.of("metric")));
        defs.add(tool("search_players",
                "Search the FIFA player database by name, nationality, club, position, or minimum overall rating.",
                props()
                        .add("name", str("Player name or part of it, e.g. \"Gabriel Barbosa\""))
                        .add("nationality", str("Country, e.g. \"Brazil\""))
                        .add("club", str("Club name or part of it, e.g. \"Flamengo\""))
                        .add("position", str("Position code, e.g. \"ST\", \"GK\""))
                        .add("position_group", enumStr("goalkeeper, defender, midfielder or forward",
                                "goalkeeper", "defender", "midfielder", "forward"))
                        .add("min_overall", num("Minimum overall rating"))
                        .add("brazilian_clubs_only", bool("Only players at clubs that appear in the Brazilian match data"))
                        .add("limit", num("Maximum players to list (default 20, max 200)")),
                List.of()));
        defs.add(tool("club_player_summary",
                "Players and average overall rating per club. Defaults to Brazilian players at Brazilian clubs.",
                props()
                        .add("nationality", str("Nationality filter (default \"Brazil\")"))
                        .add("club", str("Optional club filter"))
                        .add("position_group", enumStr("goalkeeper, defender, midfielder or forward",
                                "goalkeeper", "defender", "midfielder", "forward"))
                        .add("min_overall", num("Minimum overall rating"))
                        .add("brazilian_clubs_only", bool("Only clubs that appear in the Brazilian match data (default true)")),
                List.of()));
        defs.add(tool("dataset_info",
                "Describe the loaded datasets: match counts per source file and player count.",
                props(), List.of()));
        return defs;
    }

    // ---------- dispatch ----------

    /** Runs a tool. Invalid input raises IllegalArgumentException, which callers report as a tool error. */
    public String call(String name, Map<String, Object> args) {
        Args a = new Args(args == null ? Map.of() : args);
        return switch (name) {
            case "search_matches" -> searchMatches(a);
            case "team_record" -> teamRecord(a);
            case "head_to_head" -> headToHead(a);
            case "standings" -> standings(a);
            case "match_statistics" -> matchStatistics(a);
            case "rank_teams" -> rankTeams(a);
            case "search_players" -> searchPlayers(a);
            case "club_player_summary" -> clubPlayerSummary(a);
            case "dataset_info" -> datasetInfo();
            default -> throw new IllegalArgumentException("Unknown tool: " + name);
        };
    }

    // ---------- handlers ----------

    private String searchMatches(Args a) {
        SoccerQueries.MatchFilter f = matchFilter(a, a.optString("team"));
        int limit = a.limit(DEFAULT_LIMIT);
        List<Match> matches = queries.findMatches(f);
        if (matches.isEmpty()) {
            return "No matches found for the given criteria.";
        }
        StringBuilder sb = new StringBuilder();
        String header = describeFilter(a);
        sb.append(header.isEmpty() ? "" : header + "\n");
        sb.append(matches.size()).append(" match(es) found:\n");
        matches.stream().limit(limit).forEach(m -> sb.append("- ").append(m.describe()).append('\n'));
        if (matches.size() > limit) {
            sb.append("... (").append(matches.size() - limit).append(" more matches in dataset)\n");
        }
        return sb.toString().stripTrailing();
    }

    private String teamRecord(Args a) {
        String team = a.requireString("team");
        SoccerQueries.MatchFilter f = matchFilter(a, team);
        SoccerQueries.Record r = queries.teamRecord(f);
        if (r.played() == 0) {
            return "No matches found for " + team + " with the given criteria.";
        }
        String scope = scopeLabel(a);
        return String.format(Locale.ROOT,
                "%s record%s:%n- Matches: %d%n- Wins: %d, Draws: %d, Losses: %d%n- Goals For: %d, Goals Against: %d%n- Win rate: %.1f%%",
                r.team(), scope.isEmpty() ? "" : " (" + scope + ")", r.played(), r.wins(), r.draws(), r.losses(),
                r.goalsFor(), r.goalsAgainst(), r.winRate() * 100);
    }

    private String headToHead(Args a) {
        String teamA = a.requireString("team_a");
        String teamB = a.requireString("team_b");
        int limit = a.limit(DEFAULT_LIMIT);
        SoccerQueries.HeadToHead h = queries.headToHead(teamA, teamB, a.optString("competition"));
        if (h.matches().isEmpty()) {
            return "No matches found between " + teamA + " and " + teamB + " in the dataset.";
        }
        StringBuilder sb = new StringBuilder();
        sb.append(teamA).append(" vs ").append(teamB).append(":\n");
        h.matches().stream().limit(limit).forEach(m -> sb.append("- ").append(m.describe()).append('\n'));
        if (h.matches().size() > limit) {
            sb.append("... (").append(h.matches().size() - limit).append(" more matches in dataset)\n");
        }
        sb.append(String.format(Locale.ROOT,
                "%nHead-to-head in dataset: %s %d wins, %s %d wins, %d draws (goals %d-%d from %s's side)",
                teamA, h.winsA(), teamB, h.winsB(), h.draws(), h.goalsA(), h.goalsB(), teamA));
        return sb.toString();
    }

    private String standings(Args a) {
        int season = a.requireSeason("season");
        String competition = a.optString("competition");
        if (competition == null) {
            competition = SoccerData.SERIE_A;
        }
        List<SoccerQueries.StandingRow> rows = queries.standings(competition, season);
        if (rows.isEmpty()) {
            return "No " + competition + " matches found for " + season + ".";
        }
        boolean serieA = competition.equals(SoccerData.SERIE_A);
        StringBuilder sb = new StringBuilder();
        sb.append(season).append(' ').append(competition).append(" standings (calculated from matches):\n");
        int i = 1;
        for (SoccerQueries.StandingRow r : rows) {
            sb.append(String.format(Locale.ROOT, "%d. %s - %d pts (%dW, %dD, %dL) GF %d, GA %d, GD %+d",
                    i, r.team(), r.points(), r.wins(), r.draws(), r.losses(), r.goalsFor(), r.goalsAgainst(),
                    r.goalDifference()));
            if (i == 1) {
                sb.append(" - Champion");
            }
            if (serieA && rows.size() == 20 && i > rows.size() - 4) {
                sb.append(" - Relegation zone");
            }
            sb.append('\n');
            i++;
        }
        return sb.toString().stripTrailing();
    }

    private String matchStatistics(Args a) {
        int topWins = a.intInRange("top_wins", 5, 0, 50);
        SoccerQueries.MatchFilter f = matchFilter(a, a.optString("team"));
        SoccerQueries.Statistics s = queries.statistics(f, topWins);
        if (s.matches() == 0) {
            return "No matches found for the given criteria.";
        }
        StringBuilder sb = new StringBuilder();
        String scope = describeFilter(a);
        sb.append(scope.isEmpty() ? "Statistics (all matches in dataset)" : "Statistics (" + scope + ")")
                .append(":\n");
        sb.append(String.format(Locale.ROOT,
                "Matches: %d%nAverage goals per match: %.2f%nHome win rate: %.1f%%%nDraw rate: %.1f%%%nAway win rate: %.1f%%",
                s.matches(), s.averageGoalsPerMatch(), s.homeWinRate() * 100, s.drawRate() * 100,
                s.awayWinRate() * 100));
        if (topWins > 0 && !s.biggestWins().isEmpty()) {
            sb.append("\nBiggest wins:\n");
            int i = 1;
            for (Match m : s.biggestWins()) {
                sb.append(i++).append(". ").append(m.describe()).append('\n');
            }
        }
        return sb.toString().stripTrailing();
    }

    private String rankTeams(Args a) {
        SoccerQueries.Metric metric = SoccerQueries.Metric.parse(a.requireString("metric"));
        Integer season = a.optSeason();
        int minMatches = a.intInRange("min_matches", 10, 0, 100000);
        int limit = a.intInRange("limit", 10, 1, MAX_LIMIT);
        List<SoccerQueries.Record> ranked = queries.rankTeams(metric, season, a.optString("competition"),
                minMatches, limit);
        if (ranked.isEmpty()) {
            return "No teams qualify for the given criteria.";
        }
        StringBuilder sb = new StringBuilder();
        sb.append("Teams ranked by ").append(metric.name().toLowerCase(Locale.ROOT).replace('_', ' '))
                .append(" (min ").append(minMatches).append(" matches):\n");
        int i = 1;
        for (SoccerQueries.Record r : ranked) {
            String value = switch (metric) {
                case WINS -> r.wins() + " wins";
                case GOALS_FOR -> r.goalsFor() + " goals";
                default -> String.format(Locale.ROOT, "%.1f%%", r.winRate() * 100);
            };
            sb.append(i++).append(". ").append(r.team()).append(" - ").append(value)
                    .append(" (").append(r.played()).append(" matches)\n");
        }
        return sb.toString().stripTrailing();
    }

    private String searchPlayers(Args a) {
        SoccerQueries.PlayerFilter f = playerFilter(a, a.optBoolean("brazilian_clubs_only", false));
        int limit = a.limit(DEFAULT_LIMIT);
        List<Player> players = queries.findPlayers(f, limit);
        if (players.isEmpty()) {
            return "No players found for the given criteria.";
        }
        StringBuilder sb = new StringBuilder("Players found (sorted by overall rating):\n");
        int i = 1;
        for (Player p : players) {
            sb.append(i++).append(". ").append(p.name())
                    .append(" - Overall: ").append(p.overall())
                    .append(", Position: ").append(p.position().isEmpty() ? "n/a" : p.position())
                    .append(", Club: ").append(p.club().isEmpty() ? "n/a" : p.club());
            if (p.nationality() != null) {
                sb.append(", Nationality: ").append(p.nationality());
            }
            sb.append('\n');
        }
        return sb.toString().stripTrailing();
    }

    private String clubPlayerSummary(Args a) {
        String nationality = a.optString("nationality");
        if (nationality == null) {
            nationality = "Brazil";
        }
        SoccerQueries.PlayerFilter f = new SoccerQueries.PlayerFilter(null, nationality, a.optString("club"),
                positionGroup(a), null, a.optInt("min_overall"), a.optBoolean("brazilian_clubs_only", true));
        List<SoccerQueries.ClubSummary> clubs = queries.clubSummary(f);
        if (clubs.isEmpty()) {
            return "No players found for the given criteria.";
        }
        StringBuilder sb = new StringBuilder(nationality + " players at "
                + (f.brazilianClubsOnly() ? "Brazilian clubs" : "clubs") + ":\n");
        for (SoccerQueries.ClubSummary c : clubs) {
            sb.append(String.format(Locale.ROOT, "- %s: %d players (avg rating: %.1f)%n",
                    c.club(), c.players(), c.averageOverall()));
        }
        return sb.toString().stripTrailing();
    }

    private String datasetInfo() {
        SoccerData data = queries.data();
        StringBuilder sb = new StringBuilder("Loaded datasets:\n");
        sb.append("Matches (after removing overlaps between files): ").append(data.matches().size()).append('\n');
        data.matchesPerSource().forEach((src, n) -> sb.append("- ").append(src).append(": ").append(n).append('\n'));
        sb.append("Players: ").append(data.players().size()).append('\n');
        sb.append("Brazilian clubs in match data: ").append(data.brazilianClubKeys().size()).append('\n');
        sb.append("Rows skipped (missing/invalid date or score): ").append(data.skippedRows());
        return sb.toString();
    }

    // ---------- helpers ----------

    private SoccerQueries.MatchFilter matchFilter(Args a, String team) {
        String opponent = a.optString("opponent");
        return new SoccerQueries.MatchFilter(team, opponent, SoccerQueries.Venue.parse(a.optString("venue")),
                a.optDate("date_from"), a.optDate("date_to"), a.optString("competition"), a.optSeason(),
                a.optString("stage"));
    }

    private SoccerQueries.PlayerFilter playerFilter(Args a, boolean brazilianOnly) {
        return new SoccerQueries.PlayerFilter(a.optString("name"), a.optString("nationality"), a.optString("club"),
                positionGroup(a), a.optString("position"), a.optInt("min_overall"),
                a.optBoolean("brazilian_clubs_only", brazilianOnly));
    }

    private static Player.PositionGroup positionGroup(Args a) {
        String text = a.optString("position_group");
        return text == null ? null : Player.PositionGroup.parse(text);
    }

    /** Short description of the active filters, e.g. "2023, Brasileirão Serie A, home". */
    private static String describeFilter(Args a) {
        List<String> parts = new ArrayList<>();
        if (a.optString("team") != null && a.optString("opponent") != null) {
            parts.add(a.optString("team") + " vs " + a.optString("opponent"));
        } else if (a.optString("team") != null) {
            parts.add(a.optString("team"));
        } else if (a.optString("opponent") != null) {
            parts.add("vs " + a.optString("opponent"));
        }
        if (a.optSeason() != null) {
            parts.add(String.valueOf(a.optSeason()));
        }
        if (a.optString("competition") != null) {
            parts.add(a.optString("competition"));
        }
        if (a.optString("stage") != null) {
            parts.add("stage: " + a.optString("stage"));
        }
        String venue = a.optString("venue");
        if (venue != null && !venue.equalsIgnoreCase("any")) {
            parts.add(venue.toLowerCase(Locale.ROOT));
        }
        return String.join(", ", parts);
    }

    private static String scopeLabel(Args a) {
        List<String> parts = new ArrayList<>();
        if (a.optSeason() != null) {
            parts.add(String.valueOf(a.optSeason()));
        }
        if (a.optString("competition") != null) {
            parts.add(a.optString("competition"));
        }
        String venue = a.optString("venue");
        if (venue != null && !venue.equalsIgnoreCase("any")) {
            parts.add(venue.toLowerCase(Locale.ROOT));
        }
        return String.join(", ", parts);
    }

    private static Map<String, Object> tool(String name, String description, Props props, List<String> required) {
        Map<String, Object> schema = new LinkedHashMap<>();
        schema.put("type", "object");
        schema.put("properties", props.map());
        schema.put("required", required);
        schema.put("additionalProperties", false);
        Map<String, Object> tool = new LinkedHashMap<>();
        tool.put("name", name);
        tool.put("description", description);
        tool.put("inputSchema", schema);
        return tool;
    }

    private static Props props() {
        return new Props();
    }

    private static Map<String, Object> str(String description) {
        return Map.of("type", "string", "description", description);
    }

    private static Map<String, Object> num(String description) {
        return Map.of("type", "integer", "description", description);
    }

    private static Map<String, Object> bool(String description) {
        return Map.of("type", "boolean", "description", description);
    }

    private static Map<String, Object> enumStr(String description, String... values) {
        return Map.of("type", "string", "description", description, "enum", List.of(values));
    }

    private static final class Props {
        private final Map<String, Object> map = new LinkedHashMap<>();

        Props add(String name, Map<String, Object> schema) {
            map.put(name, schema);
            return this;
        }

        Map<String, Object> map() {
            return map;
        }
    }

    /** Typed, validated access to tool arguments. */
    static final class Args {
        private final Map<String, Object> raw;

        Args(Map<String, Object> raw) {
            this.raw = raw;
        }

        String optString(String key) {
            Object v = raw.get(key);
            if (v == null) {
                return null;
            }
            if (!(v instanceof String s)) {
                throw new IllegalArgumentException(key + " must be a string");
            }
            return s.isBlank() ? null : s.trim();
        }

        String requireString(String key) {
            String s = optString(key);
            if (s == null) {
                throw new IllegalArgumentException(key + " is required");
            }
            return s;
        }

        Integer optInt(String key) {
            Object v = raw.get(key);
            if (v == null) {
                return null;
            }
            if (v instanceof Long l) {
                return Math.toIntExact(l);
            }
            if (v instanceof Double d && d == Math.floor(d)) {
                return d.intValue();
            }
            throw new IllegalArgumentException(key + " must be an integer");
        }

        int intInRange(String key, int defaultValue, int min, int max) {
            Integer v = optInt(key);
            int value = v == null ? defaultValue : v;
            if (value < min || value > max) {
                throw new IllegalArgumentException(key + " must be between " + min + " and " + max);
            }
            return value;
        }

        int limit(int defaultValue) {
            return intInRange("limit", defaultValue, 1, MAX_LIMIT);
        }

        Integer optSeason() {
            Integer s = optInt("season");
            if (s != null && (s < MIN_SEASON || s > MAX_SEASON)) {
                throw new IllegalArgumentException("season must be a year between " + MIN_SEASON + " and " + MAX_SEASON);
            }
            return s;
        }

        int requireSeason(String key) {
            Integer s = optInt(key);
            if (s == null) {
                throw new IllegalArgumentException(key + " is required");
            }
            if (s < MIN_SEASON || s > MAX_SEASON) {
                throw new IllegalArgumentException(key + " must be a year between " + MIN_SEASON + " and " + MAX_SEASON);
            }
            return s;
        }

        boolean optBoolean(String key, boolean defaultValue) {
            Object v = raw.get(key);
            if (v == null) {
                return defaultValue;
            }
            if (v instanceof Boolean b) {
                return b;
            }
            throw new IllegalArgumentException(key + " must be true or false");
        }

        LocalDate optDate(String key) {
            String s = optString(key);
            if (s == null) {
                return null;
            }
            LocalDate d = SoccerData.parseDate(s);
            if (d == null) {
                throw new IllegalArgumentException(key + " must be YYYY-MM-DD or DD/MM/YYYY");
            }
            return d;
        }
    }
}
