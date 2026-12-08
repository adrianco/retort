package brazilsoccer.mcp;

import java.time.LocalDate;

/**
 * A single played match.
 *
 * @param date        kick-off date
 * @param competition canonical competition name, e.g. "Brasileirão Serie A", "Copa do Brasil"
 * @param season      calendar year of the season
 * @param stage       round or stage, e.g. "Round 22", "group stage", "final"; may be null
 * @param home        home club
 * @param away        away club
 * @param homeGoals   goals scored by the home club
 * @param awayGoals   goals scored by the away club
 * @param source      file the match was loaded from
 */
public record Match(LocalDate date, String competition, int season, String stage,
                    Team home, Team away, int homeGoals, int awayGoals, String source) {

    /** Winner side: 1 = home, -1 = away, 0 = draw. */
    public int outcome() {
        return Integer.compare(homeGoals, awayGoals);
    }

    /** Human-readable line, e.g. "2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Serie A Round 22)". */
    public String describe() {
        String where = stage == null ? competition : competition + " " + stage;
        return date + ": " + home.label() + " " + homeGoals + "-" + awayGoals + " " + away.label()
                + " (" + where + ")";
    }
}
