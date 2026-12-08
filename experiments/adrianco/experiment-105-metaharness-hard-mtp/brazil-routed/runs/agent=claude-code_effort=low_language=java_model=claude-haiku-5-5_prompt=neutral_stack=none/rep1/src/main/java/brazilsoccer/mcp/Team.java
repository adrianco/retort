package brazilsoccer.mcp;

/**
 * A club as it appears in the data.
 *
 * @param key   normalised identity: lower-case, accent-free, punctuation-free base name
 * @param state optional two-letter state code (e.g. "SP"), used to tell apart clubs that share a name
 * @param name  display name without the state suffix
 */
public record Team(String key, String state, String name) {

    /** Display form, e.g. "Palmeiras-SP" or "Flamengo". */
    public String label() {
        return state == null ? name : name + "-" + state;
    }
}
