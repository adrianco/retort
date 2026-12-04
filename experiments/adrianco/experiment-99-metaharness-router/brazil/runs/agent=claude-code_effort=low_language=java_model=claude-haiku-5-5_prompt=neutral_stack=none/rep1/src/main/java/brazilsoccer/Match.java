package brazilsoccer;

import java.time.LocalDate;

/**
 * One football match. Team keys are canonical (see {@link TeamNames#key}) and are what
 * queries compare; display names keep the dataset's original spelling for output.
 */
public record Match(
        LocalDate date,
        String competition,
        int season,
        String round,
        String homeDisplay,
        String awayDisplay,
        String homeKey,
        String awayKey,
        int homeGoals,
        int awayGoals) {

    public int totalGoals() {
        return homeGoals + awayGoals;
    }

    public int margin() {
        return Math.abs(homeGoals - awayGoals);
    }

    /**
     * Identity across overlapping source files. Sources disagree on exact dates (time zones,
     * re-scheduling), but within one competition and season an ordered home/away pairing is unique.
     */
    public String identity() {
        return competition + "|" + season + "|" + homeKey + "|" + awayKey;
    }
}
