package com.brazil.mcp;

public record Player(Long id, String name, Integer age, String nationality, Integer overall, Integer potential,
                     String club, String position, Integer jerseyNumber, String height, String weight) {
    public String describe() {
        return name + " - Overall: " + overall + (potential != null ? ", Potential: " + potential : "")
            + ", Position: " + position + ", Club: " + club + ", Nationality: " + nationality;
    }
}
