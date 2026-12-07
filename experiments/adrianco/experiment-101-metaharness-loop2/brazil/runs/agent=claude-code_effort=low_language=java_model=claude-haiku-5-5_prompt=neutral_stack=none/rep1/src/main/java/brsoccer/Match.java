package brsoccer;

import java.time.LocalDate;

/**
 * One played match, with team keys already normalized.
 *
 * @param round       display label such as "Round 22" or "group stage"; may be empty
 * @param finalMatch  true when the match is the decider of its competition and season
 */
public record Match(
        LocalDate date,
        Competition competition,
        int season,
        String round,
        String homeKey,
        String awayKey,
        int homeGoals,
        int awayGoals,
        boolean finalMatch) {

    public boolean involves(String key) {
        return homeKey.equals(key) || awayKey.equals(key);
    }

    public boolean isHome(String key) {
        return homeKey.equals(key);
    }

    public String opponentOf(String key) {
        return isHome(key) ? awayKey : homeKey;
    }

    public int goalsFor(String key) {
        return isHome(key) ? homeGoals : awayGoals;
    }

    public int goalsAgainst(String key) {
        return isHome(key) ? awayGoals : homeGoals;
    }

    /** Result from the perspective of {@code key}: 'W', 'D' or 'L'. */
    public char resultFor(String key) {
        int gf = goalsFor(key);
        int ga = goalsAgainst(key);
        return gf > ga ? 'W' : gf < ga ? 'L' : 'D';
    }

    /**
     * Identity used to remove the same fixture when several files list it. Source files occasionally
     * disagree on the date by a day, but a team pair meets at most once per orientation in a season.
     */
    public String identity() {
        return competition + "|" + season + "|" + homeKey + "|" + awayKey;
    }
}
