package com.brazil.mcp;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** Minimal RFC-4180 CSV reader: quoted fields, "" escapes, CRLF/LF, UTF-8 BOM. */
public final class CsvParser {
    private CsvParser() {}

    public static List<List<String>> parse(Path path) throws IOException {
        String text = Files.readString(path, StandardCharsets.UTF_8);
        if (text.startsWith("\uFEFF")) text = text.substring(1);
        List<List<String>> rows = new ArrayList<>();
        List<String> row = new ArrayList<>();
        StringBuilder field = new StringBuilder();
        boolean inQuotes = false;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < text.length() && text.charAt(i + 1) == '"') { field.append('"'); i++; }
                    else inQuotes = false;
                } else field.append(c);
            } else if (c == '"') {
                inQuotes = true;
            } else if (c == ',') {
                row.add(field.toString()); field.setLength(0);
            } else if (c == '\r') {
                // swallow, newline handled by \n
            } else if (c == '\n') {
                row.add(field.toString()); field.setLength(0);
                if (!row.stream().allMatch(String::isBlank)) rows.add(row);
                row = new ArrayList<>();
            } else field.append(c);
        }
        if (field.length() > 0 || !row.isEmpty()) {
            row.add(field.toString());
            if (!row.stream().allMatch(String::isBlank)) rows.add(row);
        }
        return rows;
    }

    /** Rows as header-name -> value maps, preserving header order. */
    public static List<Row> parseRows(Path path) throws IOException {
        List<List<String>> rows = parse(path);
        if (rows.isEmpty()) return List.of();
        List<String> header = rows.get(0);
        List<Row> out = new ArrayList<>();
        for (int r = 1; r < rows.size(); r++) {
            List<String> cells = rows.get(r);
            java.util.LinkedHashMap<String, String> map = new java.util.LinkedHashMap<>();
            for (int c = 0; c < header.size(); c++) map.put(header.get(c), c < cells.size() ? cells.get(c) : "");
            out.add(new Row(map));
        }
        return out;
    }

    public record Row(java.util.Map<String, String> values) {
        public String get(String... names) {
            for (String n : names) {
                String v = values.get(n);
                if (v != null && !v.isBlank()) return v.trim();
            }
            return "";
        }
        public Integer getInt(String... names) {
            String v = get(names);
            if (v.isBlank()) return null;
            try { return (int) Math.round(Double.parseDouble(v)); } catch (NumberFormatException e) { return null; }
        }
        public Double getDouble(String... names) {
            String v = get(names);
            if (v.isBlank()) return null;
            try { return Double.parseDouble(v); } catch (NumberFormatException e) { return null; }
        }
    }
}
