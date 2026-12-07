package brsoccer;

import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Parses the date formats found in the datasets and in user queries:
 * ISO "2023-09-24" (optionally followed by a time), Brazilian "29/03/2003" and "2003.03.29".
 */
public final class Dates {

    private static final Pattern ISO = Pattern.compile("(\\d{4})-(\\d{2})-(\\d{2})(?:[ T].*)?");
    private static final Pattern BRAZILIAN = Pattern.compile("(\\d{2})/(\\d{2})/(\\d{4})(?:[ T].*)?");
    private static final Pattern DOTTED = Pattern.compile("(\\d{4})\\.(\\d{2})\\.(\\d{2})");

    private Dates() {
    }

    /** Returns the calendar date, or throws IllegalArgumentException if the format is unrecognised. */
    public static LocalDate parse(String raw) {
        String s = raw == null ? "" : raw.trim();
        Matcher m = ISO.matcher(s);
        if (m.matches()) {
            return LocalDate.of(Integer.parseInt(m.group(1)), Integer.parseInt(m.group(2)), Integer.parseInt(m.group(3)));
        }
        m = BRAZILIAN.matcher(s);
        if (m.matches()) {
            return LocalDate.of(Integer.parseInt(m.group(3)), Integer.parseInt(m.group(2)), Integer.parseInt(m.group(1)));
        }
        m = DOTTED.matcher(s);
        if (m.matches()) {
            return LocalDate.of(Integer.parseInt(m.group(1)), Integer.parseInt(m.group(2)), Integer.parseInt(m.group(3)));
        }
        throw new IllegalArgumentException("Unrecognised date '" + raw + "'; use YYYY-MM-DD or DD/MM/YYYY");
    }

    /** Formats a date as ISO yyyy-MM-dd. */
    public static String format(LocalDate date) {
        return date.format(DateTimeFormatter.ISO_LOCAL_DATE);
    }
}
