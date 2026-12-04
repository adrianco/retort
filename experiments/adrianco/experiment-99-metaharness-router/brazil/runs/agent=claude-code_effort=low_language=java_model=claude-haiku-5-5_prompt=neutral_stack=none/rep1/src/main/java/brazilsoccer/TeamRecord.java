package brazilsoccer;

/** Aggregated results for one team over a set of matches. */
public record TeamRecord(String team, int played, int wins, int draws, int losses, int goalsFor, int goalsAgainst) {

    public int points() {
        return 3 * wins + draws;
    }

    public int goalDifference() {
        return goalsFor - goalsAgainst;
    }

    public double winRate() {
        return played == 0 ? 0.0 : (double) wins / played;
    }
}
