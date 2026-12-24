package com.brazil.mcp;

import java.text.Normalizer;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Normalizes Brazilian team names across datasets: strips accents, state
 * suffixes ("Palmeiras-SP", "América - MG"), parenthetical country codes
 * ("Nacional (URU)"), and maps long formal names to short canonical keys.
 */
public final class TeamNormalizer {
    private static final Pattern STATE_SUFFIX = Pattern.compile("\\s*-\\s*[A-Z]{2}$");
    private static final Pattern PARENS = Pattern.compile("\\s*\\([^)]*\\)");
    private static final Pattern NON_ALNUM = Pattern.compile("[^\\p{L}\\p{N} ]+");

    private static final Map<String, String> ALIASES = Map.ofEntries(
        Map.entry("sport club corinthians paulista", "corinthians"),
        Map.entry("corinthians paulista", "corinthians"),
        Map.entry("fluminense football club", "fluminense"),
        Map.entry("fluminense fc", "fluminense"),
        Map.entry("sao paulo fc", "sao paulo"),
        Map.entry("sao paulo football club", "sao paulo"),
        Map.entry("athletico paranaense", "athletico pr"),
        Map.entry("atletico paranaense", "athletico pr"),
        Map.entry("club athletico paranaense", "athletico pr"),
        Map.entry("santos fc", "santos"),
        Map.entry("botafogo de futebol e regatas", "botafogo"),
        Map.entry("botafogo fr", "botafogo"),
        Map.entry("gremio fbpa", "gremio"),
        Map.entry("gremio foot ball porto alegrense", "gremio"),
        Map.entry("flamengo cr", "flamengo"),
        Map.entry("clube de regatas do flamengo", "flamengo"),
        Map.entry("ec bahia", "bahia"),
        Map.entry("esporte clube bahia", "bahia"),
        Map.entry("ec vitoria", "vitoria"),
        Map.entry("sport club internacional", "internacional"),
        Map.entry("sc internacional", "internacional"),
        Map.entry("cruzeiro esporte clube", "cruzeiro"),
        Map.entry("atletico mineiro", "atletico mg"),
        Map.entry("club atletico mineiro", "atletico mg"),
        Map.entry("atletico", "atletico mg"),
        Map.entry("athletico", "athletico pr"),
        Map.entry("vasco", "vasco da gama"),
        Map.entry("gremio", "gremio")
    );

    private TeamNormalizer() {}

    /** Comparison key: accent-free, lower-case, suffix/parenthesis-free, alias-resolved. */
    public static String key(String name) {
        if (name == null) return "";
        // State suffix distinguishes Atlético-MG from Atlético-PR, which
        // would otherwise collapse to the same key once the suffix is stripped.
        var suffix = STATE_SUFFIX.matcher(name.trim());
        String suffixCode = suffix.find() ? suffix.group().trim().replace("-", "").toUpperCase(Locale.ROOT) : "";
        String stripped = display(name);
        String base = stripAccents(stripped).toLowerCase(Locale.ROOT);
        base = NON_ALNUM.matcher(base).replaceAll(" ").trim().replaceAll("\\s+", " ");
        // Drop trailing club suffix tokens, e.g. "Fortaleza FC", "Vasco da Gama RJ".
        String[] tokens = base.split(" ");
        Set<String> drop = Set.of("fc", "rj", "sp", "mg", "rs", "pr", "ba", "pe", "ce", "go", "df", "es", "pb", "sc");
        while (tokens.length > 1 && drop.contains(tokens[tokens.length - 1])) {
            tokens = java.util.Arrays.copyOf(tokens, tokens.length - 1);
            base = String.join(" ", tokens);
        }
        if ("PR".equals(suffixCode) && (base.equals("atletico") || base.equals("athletico"))) return "athletico pr";
        if ("MG".equals(suffixCode) && base.equals("atletico")) return "atletico mg";
        return ALIASES.getOrDefault(base, base);
    }

    /** Human display name with state suffix / parenthetical removed, accents kept. */
    public static String display(String name) {
        if (name == null) return "";
        String s = name.trim();
        s = PARENS.matcher(s).replaceAll("").trim();
        s = STATE_SUFFIX.matcher(s).replaceAll("").trim();
        return s;
    }

    public static boolean matches(String teamName, String query) {
        if (teamName == null || query == null || query.isBlank()) return false;
        String tk = key(teamName), qk = key(query);
        if (tk.equals(qk)) return true;
        // Short queries match when the canonical key starts with / contains the query as a word phrase.
        return tk.startsWith(qk + " ") || tk.contains(" " + qk) || qk.startsWith(tk + " ");
    }

    static String stripAccents(String s) {
        return Normalizer.normalize(s, Normalizer.Form.NFD).replaceAll("\\p{M}", "");
    }
}
