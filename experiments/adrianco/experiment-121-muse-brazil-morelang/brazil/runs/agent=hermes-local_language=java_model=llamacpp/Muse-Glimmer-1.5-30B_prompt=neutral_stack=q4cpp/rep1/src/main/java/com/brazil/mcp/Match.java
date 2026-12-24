package com.brazil.mcp;

import java.time.LocalDate;

public record Match(String competition, String homeTeam, String awayTeam, int homeGoals, int awayGoals,
                    Integer season, String round, String stage, LocalDate date, String source,
                    String homeKey, String awayKey) {
    public String homeKey() { return homeKey; }
    public String awayKey() { return awayKey; }
    public String describe() {
        StringBuilder sb = new StringBuilder();
        if (date != null) sb.append(date).append(": ");
        sb.append(homeTeam).append(' ').append(homeGoals).append('-').append(awayGoals).append(' ').append(awayTeam);
        if (competition != null) sb.append(" (").append(competition);
        if (round != null && !round.isBlank()) sb.append(" Round ").append(round);
        if (stage != null && !stage.isBlank()) sb.append(" - ").append(stage);
        if (competition != null) sb.append(')');
        return sb.toString();
    }
}
