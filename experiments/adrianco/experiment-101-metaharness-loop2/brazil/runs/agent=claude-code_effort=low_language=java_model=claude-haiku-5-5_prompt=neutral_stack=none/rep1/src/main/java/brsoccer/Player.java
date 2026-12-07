package brsoccer;

/** A player row from the FIFA player dataset. */
public record Player(
        String id,
        String name,
        int age,
        String nationality,
        int overall,
        int potential,
        String club,
        String position,
        String jerseyNumber,
        String value) {
}
