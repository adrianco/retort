package brazilsoccer.mcp;

/**
 * A player from the FIFA player database.
 *
 * @param name        player name
 * @param age         age in years
 * @param nationality country name, e.g. "Brazil"
 * @param overall     FIFA overall rating
 * @param potential   FIFA potential rating
 * @param club        current club as recorded (may be empty)
 * @param position    primary position code, e.g. "ST", "CDM" (may be empty)
 * @param jerseyNumber shirt number (may be null)
 * @param valueEuros  market value in euros (may be null)
 * @param wageEuros   weekly wage in euros (may be null)
 */
public record Player(String name, Integer age, String nationality, int overall, Integer potential,
                     String club, String position, Integer jerseyNumber, Double valueEuros,
                     Double wageEuros) {

    public enum PositionGroup {
        GOALKEEPER, DEFENDER, MIDFIELDER, FORWARD;

        /** Maps a free-text group ("forward", "defender", ...) or position code to a group. */
        public static PositionGroup parse(String text) {
            String t = text.trim().toLowerCase(java.util.Locale.ROOT);
            return switch (t) {
                case "goalkeeper", "gk", "keeper" -> GOALKEEPER;
                case "defender", "defence", "defense", "back" -> DEFENDER;
                case "midfielder", "midfield", "mid" -> MIDFIELDER;
                case "forward", "attacker", "striker", "fw" -> FORWARD;
                default -> null;
            };
        }

        public boolean contains(String positionCode) {
            if (positionCode == null) {
                return false;
            }
            return switch (this) {
                case GOALKEEPER -> positionCode.equals("GK");
                case DEFENDER -> java.util.Set.of("CB", "LB", "RB", "LWB", "RWB", "LCB", "RCB").contains(positionCode);
                case MIDFIELDER -> java.util.Set.of("CM", "CDM", "CAM", "LM", "RM", "LCM", "RCM",
                        "LDM", "RDM", "LAM", "RAM").contains(positionCode);
                case FORWARD -> java.util.Set.of("ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS")
                        .contains(positionCode);
            };
        }
    }
}
