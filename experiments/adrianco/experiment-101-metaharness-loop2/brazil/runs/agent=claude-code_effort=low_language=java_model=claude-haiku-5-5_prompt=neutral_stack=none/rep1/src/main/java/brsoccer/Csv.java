package brsoccer;

import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * RFC 4180 style CSV reader: quoted fields, doubled quotes, embedded commas and newlines,
 * CRLF or LF line endings, and an optional UTF-8 byte-order mark. Input is read as UTF-8.
 */
public final class Csv {

    private Csv() {
    }

    /** Reads a CSV file into one map per data row, keyed by trimmed header name. */
    public static List<Map<String, String>> read(Path path) throws IOException {
        return parse(Files.readString(path, StandardCharsets.UTF_8));
    }

    /** Parses CSV text; the first record is the header row. */
    public static List<Map<String, String>> parse(String text) {
        List<List<String>> records = tokenize(text);
        List<Map<String, String>> rows = new ArrayList<>();
        if (records.isEmpty()) {
            return rows;
        }
        List<String> header = records.get(0);
        for (int i = 1; i < records.size(); i++) {
            List<String> values = records.get(i);
            Map<String, String> row = new LinkedHashMap<>();
            for (int c = 0; c < header.size(); c++) {
                row.put(header.get(c), c < values.size() ? values.get(c) : "");
            }
            rows.add(row);
        }
        return rows;
    }

    private static List<List<String>> tokenize(String t) {
        List<List<String>> records = new ArrayList<>();
        List<String> record = new ArrayList<>();
        StringBuilder field = new StringBuilder();
        boolean inQuotes = false;
        int n = t.length();
        int i = (n > 0 && t.charAt(0) == '\uFEFF') ? 1 : 0;
        for (; i < n; i++) {
            char c = t.charAt(i);
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < n && t.charAt(i + 1) == '"') {
                        field.append('"');
                        i++;
                    } else {
                        inQuotes = false;
                    }
                } else {
                    field.append(c);
                }
                continue;
            }
            switch (c) {
                case '"' -> inQuotes = true;
                case ',' -> {
                    record.add(field.toString().trim());
                    field.setLength(0);
                }
                case '\r' -> {
                }
                case '\n' -> {
                    record.add(field.toString().trim());
                    field.setLength(0);
                    if (!isBlankRecord(record)) {
                        records.add(record);
                    }
                    record = new ArrayList<>();
                }
                default -> field.append(c);
            }
        }
        if (inQuotes) {
            throw new IllegalArgumentException("unterminated quoted field in CSV input");
        }
        if (field.length() > 0 || !record.isEmpty()) {
            record.add(field.toString().trim());
            if (!isBlankRecord(record)) {
                records.add(record);
            }
        }
        return records;
    }

    private static boolean isBlankRecord(List<String> record) {
        return record.size() == 1 && record.get(0).isEmpty();
    }
}
