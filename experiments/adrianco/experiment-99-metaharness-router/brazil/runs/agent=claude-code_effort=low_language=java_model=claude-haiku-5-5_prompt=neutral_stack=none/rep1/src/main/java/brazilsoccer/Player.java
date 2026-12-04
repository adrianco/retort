package brazilsoccer;

import java.util.Optional;

/** A player row from the FIFA player dataset. */
public record Player(
        long id,
        String name,
        int age,
        String nationality,
        int overall,
        int potential,
        String club,
        String position,
        Optional<Integer> jerseyNumber) {
}
