package brsoccer;

import java.util.Arrays;
import java.util.List;
import java.util.Optional;

/** The competitions covered by the datasets, with the names users may type for each. */
public enum Competition {

    BRASILEIRAO("Brasileirão Serie A", true, "brasileirao", "serie a", "brasileirao serie a", "campeonato brasileiro"),
    SERIE_B("Brasileirão Serie B", true, "serie b", "brasileirao serie b"),
    SERIE_C("Brasileirão Serie C", true, "serie c", "brasileirao serie c"),
    COPA_DO_BRASIL("Copa do Brasil", false, "copa do brasil", "copa brasil"),
    LIBERTADORES("Copa Libertadores", false, "libertadores", "copa libertadores");

    private final String label;
    private final boolean league;
    private final List<String> names;

    Competition(String label, boolean league, String... names) {
        this.label = label;
        this.league = league;
        this.names = Arrays.asList(names);
    }

    public String label() {
        return label;
    }

    /** True for round-robin leagues, where standings can be calculated. */
    public boolean isLeague() {
        return league;
    }

    /** Resolves user input such as "Copa do Brasil", "brasileirão" or "libertadores". */
    public static Optional<Competition> find(String input) {
        if (input == null) {
            return Optional.empty();
        }
        String folded = Teams.fold(input);
        for (Competition c : values()) {
            if (c.names.contains(folded) || Teams.fold(c.label).equals(folded)) {
                return Optional.of(c);
            }
        }
        return Optional.empty();
    }

    /** Like {@link #find(String)} but throws with the list of accepted names. */
    public static Competition parse(String input) {
        return find(input).orElseThrow(() -> new IllegalArgumentException(
                "Unknown competition '" + input + "'. Use one of: brasileirao, serie_b, serie_c, copa_do_brasil, libertadores"));
    }
}
