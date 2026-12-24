package com.brazil.mcp;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import java.util.List;

/** Parses ISO ("2023-09-24", "2012-05-19 18:30:00") and Brazilian ("29/03/2003") dates. */
public final class Dates {
    private static final List<DateTimeFormatter> DATE_TIME = List.of(
        DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss"),
        DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm"),
        DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm:ss"),
        DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm")
    );
    private static final List<DateTimeFormatter> DATE_ONLY = List.of(
        DateTimeFormatter.ofPattern("yyyy-MM-dd"),
        DateTimeFormatter.ofPattern("dd/MM/yyyy"),
        DateTimeFormatter.ofPattern("yyyy/MM/dd")
    );

    private Dates() {}

    public static LocalDate parseDate(String raw) {
        if (raw == null || raw.isBlank()) return null;
        String s = raw.trim();
        for (DateTimeFormatter f : DATE_TIME) {
            try { return LocalDateTime.parse(s, f).toLocalDate(); } catch (DateTimeParseException ignored) {}
        }
        for (DateTimeFormatter f : DATE_ONLY) {
            try { return LocalDate.parse(s, f); } catch (DateTimeParseException ignored) {}
        }
        return null;
    }

    public static String format(LocalDate d) { return d == null ? null : d.toString(); }
}
