package brazilsoccer.mcp;

import java.text.Normalizer;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Normalises the many team-name variants found across the datasets, e.g.
 * "Palmeiras-SP", "Palmeiras", "Sociedade Esportiva Palmeiras", "São Paulo", "Sao Paulo",
 * "Nacional (URU)", "Boavista Sport Club (antigo ...) - RJ".
 */
public final class TeamNames {

    private static final Pattern PARENTHESES = Pattern.compile("\\([^)]*\\)");
    private static final Pattern STATE_SUFFIX = Pattern.compile("(?:\\s*-\\s*|\\s+)([A-Z]{2})$");
    /** Brazilian federative units. Only these count as a state suffix ("FC" in "Fortaleza FC" does not). */
    private static final Set<String> STATES = Set.of("AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO",
            "MA", "MT", "MS", "MG", "PA", "PB", "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP",
            "SE", "TO");
    private static final Pattern COUNTRY_SUFFIX = Pattern.compile("(?:\\s*-\\s*|\\s+)([A-Z]{3})$");
    private static final Pattern NON_ALNUM = Pattern.compile("[^a-z0-9]+");

    private TeamNames() {
    }

    /** Parses a raw team name, using {@code fallbackState} when the name carries no state suffix. */
    public static Team parse(String raw, String fallbackState) {
        String s = raw == null ? "" : raw.trim();
        String state = null;
        String base = PARENTHESES.matcher(s).replaceAll(" ").replaceAll("\\s+", " ").trim();
        var stateMatch = STATE_SUFFIX.matcher(base);
        if (stateMatch.find() && STATES.contains(stateMatch.group(1))) {
            state = stateMatch.group(1);
            base = base.substring(0, stateMatch.start()).trim();
        } else {
            base = COUNTRY_SUFFIX.matcher(base).replaceFirst("").trim();
        }
        if (state == null && fallbackState != null && !fallbackState.isBlank()) {
            state = fallbackState.trim().toUpperCase(Locale.ROOT);
        }
        return new Team(normalise(base), state, base);
    }

    /** Lower-case, accent-free, alphanumeric words separated by single spaces. */
    public static String normalise(String text) {
        String decomposed = Normalizer.normalize(text, Normalizer.Form.NFD).replaceAll("\\p{M}+", "");
        String lower = decomposed.toLowerCase(Locale.ROOT);
        String words = NON_ALNUM.matcher(lower).replaceAll(" ").trim();
        // "Athletico-PR" and "Atlético-PR" name the same club; the files use both spellings.
        return words.replaceAll("\\bathletico\\b", "atletico");
    }

    /** Set of words in a normalised name. */
    public static Set<String> tokens(String normalisedName) {
        if (normalisedName.isEmpty()) {
            return Set.of();
        }
        return new HashSet<>(Arrays.asList(normalisedName.split(" ")));
    }

    /**
     * True when a free-text query refers to the team. Every word of the query must appear in the
     * team's name ("Flamengo" matches "Clube de Regatas do Flamengo"; "Atletico" matches both
     * Atletico clubs). If the query carries a state ("Palmeiras-SP"), a team with a different
     * known state does not match.
     */
    public static boolean matches(Team team, String query) {
        if (team == null || query == null || query.isBlank()) {
            return false;
        }
        Team q = parse(query, null);
        if (q.key().isEmpty()) {
            return false;
        }
        if (q.state() != null && team.state() != null && !q.state().equals(team.state())) {
            return false;
        }
        return tokens(team.key()).containsAll(tokens(q.key()));
    }

    /** True when the normalised club name (e.g. "cr flamengo") contains the team's name words. */
    public static boolean clubMatches(String normalisedClub, String normalisedTeamKey) {
        if (normalisedTeamKey.isEmpty() || normalisedClub.isEmpty()) {
            return false;
        }
        return tokens(normalisedClub).containsAll(tokens(normalisedTeamKey));
    }
}
