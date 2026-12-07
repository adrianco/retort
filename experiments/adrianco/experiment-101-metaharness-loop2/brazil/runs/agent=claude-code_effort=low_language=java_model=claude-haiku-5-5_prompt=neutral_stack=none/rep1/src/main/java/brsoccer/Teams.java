package brsoccer;

import java.text.Normalizer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Normalizes Brazilian club names so that variants such as "Palmeiras-SP", "Palmeiras",
 * "Sociedade Esportiva Palmeiras" or "São Paulo" / "Sao Paulo" resolve to one matching key.
 *
 * <p>Known limitation: clubs sharing a base name in other states (for example América-MG and
 * América-RN) share a key. Atlético-GO is distinguished from Atlético-MG explicitly.
 */
public final class Teams {

    private static final Pattern PARENTHESES = Pattern.compile("\\([^)]*\\)");
    private static final Pattern UF_SUFFIX = Pattern.compile("\\s*-\\s*[A-Za-z]{2,3}$");
    private static final Pattern NON_ALNUM = Pattern.compile("[^a-z0-9]+");
    /** Brazilian state codes and club abbreviations (FC, EC, AC) that appear as stray tokens. */
    private static final Set<String> ABBREVIATIONS = Set.of(
            "ac", "al", "ap", "am", "ba", "ce", "df", "ec", "es", "fc", "go", "ma", "mt", "ms", "mg",
            "pa", "pb", "pr", "pe", "pi", "rj", "rn", "rs", "ro", "rr", "sc", "se", "sp", "to");

    /** Folded full club names that should map onto the shorter key used in the datasets. */
    private static final Map<String, String> ALIASES = Map.ofEntries(
            Map.entry("sport club corinthians paulista", "corinthians"),
            Map.entry("sociedade esportiva palmeiras", "palmeiras"),
            Map.entry("clube de regatas do flamengo", "flamengo"),
            Map.entry("sao paulo futebol clube", "sao paulo"),
            Map.entry("athletico paranaense", "athletico"),
            Map.entry("atletico paranaense", "athletico"),
            Map.entry("club athletico paranaense", "athletico"),
            Map.entry("atletico mineiro", "atletico"),
            Map.entry("red bull bragantino", "bragantino"),
            Map.entry("gremio foot ball porto alegrense", "gremio"),
            Map.entry("vasco da gama", "vasco"),
            Map.entry("fluminense football club", "fluminense"),
            Map.entry("santos futebol clube", "santos"),
            Map.entry("cruzeiro esporte clube", "cruzeiro"),
            Map.entry("esporte clube bahia", "bahia"));

    private Teams() {
    }

    /**
     * Returns the canonical matching key for a raw team name: parenthesised notes and a trailing
     * state or country code are removed, accents are stripped, the text is lower-cased and
     * known long-form names are mapped to their short form.
     */
    public static String key(String raw) {
        if (raw == null) {
            return "";
        }
        String s = PARENTHESES.matcher(raw).replaceAll(" ").trim();
        boolean goias = UF_SUFFIX.matcher(s).find() && s.toUpperCase(Locale.ROOT).endsWith("GO");
        s = UF_SUFFIX.matcher(s).replaceFirst("");
        String folded = fold(s);
        List<String> tokens = new ArrayList<>();
        for (String t : folded.split(" ")) {
            if (!t.isEmpty() && !ABBREVIATIONS.contains(t)) {
                tokens.add(t);
            }
        }
        String base = String.join(" ", tokens);
        if (goias && base.equals("atletico")) {
            return "atletico goianiense";
        }
        return ALIASES.getOrDefault(base, base);
    }

    /** Lower-cases, strips accents and collapses every non-alphanumeric run to a single space. */
    public static String fold(String s) {
        String decomposed = Normalizer.normalize(s, Normalizer.Form.NFD).replaceAll("\\p{M}+", "");
        return NON_ALNUM.matcher(decomposed.toLowerCase(Locale.ROOT)).replaceAll(" ").trim();
    }

    /** Human-readable form of a key, e.g. "sao paulo" becomes "Sao Paulo". */
    public static String display(String key) {
        StringBuilder sb = new StringBuilder();
        for (String word : key.split(" ")) {
            if (word.isEmpty()) {
                continue;
            }
            if (sb.length() > 0) {
                sb.append(' ');
            }
            sb.append(Character.toUpperCase(word.charAt(0))).append(word.substring(1));
        }
        return sb.toString();
    }
}
