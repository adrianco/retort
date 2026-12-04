package brazilsoccer;

import java.util.List;
import java.util.Set;

/**
 * In-memory view of every loaded source. Immutable after construction.
 *
 * @param matches        all matches, de-duplicated across overlapping files
 * @param players        all FIFA player rows
 * @param brazilianClubs canonical keys of clubs that appear in the Brazilian league data
 * @param sourceCounts   number of rows contributed by each source file (for diagnostics)
 */
public record Dataset(List<Match> matches, List<Player> players, Set<String> brazilianClubs,
                      java.util.Map<String, Integer> sourceCounts) {

    public Dataset {
        matches = List.copyOf(matches);
        players = List.copyOf(players);
        brazilianClubs = Set.copyOf(brazilianClubs);
        sourceCounts = java.util.Map.copyOf(sourceCounts);
    }
}
