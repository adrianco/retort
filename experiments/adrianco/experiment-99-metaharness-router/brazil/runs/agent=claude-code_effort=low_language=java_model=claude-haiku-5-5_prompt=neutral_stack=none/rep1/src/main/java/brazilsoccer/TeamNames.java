package brazilsoccer;

import java.text.Normalizer;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Normalizes the inconsistent team names found across the datasets.
 *
 * <p>The same club appears as "Palmeiras-SP", "Palmeiras", "Palmeiras SP", "Sport Club
 * Corinthians Paulista", "EC Bahia", "Vasco Da Gama RJ", "Vasco" and "Grêmio" / "Gremio".
 * {@link #key(String)} maps all of these to one comparable key. A state code is dropped
 * unless it is needed to tell two clubs apart (Atlético-MG vs Atlético-GO vs Atlético-PR).
 */
public final class TeamNames {

    private static final String STATE_CODES =
            "AC|AL|AP|AM|BA|CE|DF|ES|GO|MA|MT|MS|MG|PA|PB|PR|PE|PI|RJ|RN|RS|RO|RR|SC|SP|SE|TO";

    /** Group 1 = base name; group 2 = hyphenated state ("-SP"); group 3 = spaced state ("RJ"). */
    private static final Pattern STATE_SUFFIX = Pattern.compile(
            "^(.*?)\\s*(?:-\\s*([A-Za-z]{2})|\\s+((?i:" + STATE_CODES + ")))$");
    private static final Pattern PARENTHETICAL = Pattern.compile("\\([^)]*\\)");
    private static final Pattern CLUB_PREFIX = Pattern.compile("^(ec|fc|sc|ac) ");
    private static final Pattern CLUB_SUFFIX = Pattern.compile(" (ec|fc|sc|ac)$");

    /** Clubs whose state code is significant: state-qualified form to canonical key. */
    private static final Map<String, String> STATE_QUALIFIED = Map.of(
            "atletico-mg", "atletico mineiro",
            "atletico-pr", "athletico paranaense",
            "athletico-pr", "athletico paranaense",
            "atletico-go", "atletico goianiense");

    /** Normalized base name to canonical key, for well-known alternative spellings. */
    private static final Map<String, String> BASE_ALIASES = Map.of(
            "sport club corinthians paulista", "corinthians",
            "atletico paranaense", "athletico paranaense",
            "vasco", "vasco da gama");

    private TeamNames() {
    }

    /** Human-friendly name: state code and parenthetical notes removed (kept only when ambiguous). */
    public static String displayName(String raw) {
        if (raw == null) {
            return "";
        }
        String cleaned = squeeze(PARENTHETICAL.matcher(raw).replaceAll(" "));
        Matcher m = STATE_SUFFIX.matcher(cleaned);
        if (!m.matches()) {
            return cleaned;
        }
        String base = squeeze(m.group(1));
        String state = state(m).toUpperCase(Locale.ROOT);
        boolean ambiguous = STATE_QUALIFIED.containsKey(normalizeText(base) + "-" + state.toLowerCase(Locale.ROOT));
        return ambiguous ? base + "-" + state : base;
    }

    /** Canonical comparison key for a team name as written in any dataset. */
    public static String key(String raw) {
        if (raw == null) {
            return "";
        }
        String cleaned = squeeze(PARENTHETICAL.matcher(raw).replaceAll(" "));
        Matcher m = STATE_SUFFIX.matcher(cleaned);
        if (m.matches()) {
            String base = normalizeText(m.group(1));
            String mapped = STATE_QUALIFIED.get(base + "-" + state(m).toLowerCase(Locale.ROOT));
            return mapped != null ? mapped : clubKey(base);
        }
        return clubKey(normalizeText(cleaned));
    }

    /** Lower-cases, strips accents and punctuation, and collapses whitespace. */
    public static String normalizeText(String raw) {
        if (raw == null) {
            return "";
        }
        String decomposed = Normalizer.normalize(raw, Normalizer.Form.NFD).replaceAll("\\p{M}+", "");
        return decomposed.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9]+", " ").trim();
    }

    private static String clubKey(String normalizedBase) {
        String s = CLUB_PREFIX.matcher(normalizedBase).replaceFirst("");
        s = CLUB_SUFFIX.matcher(s).replaceFirst("");
        return BASE_ALIASES.getOrDefault(s, s);
    }

    private static String state(Matcher m) {
        return m.group(2) != null ? m.group(2) : m.group(3);
    }

    private static String squeeze(String s) {
        return s.trim().replaceAll("\\s+", " ");
    }
}
