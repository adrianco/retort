package com.brazil.mcp;

import java.util.*;

/** Minimal JSON parser / serializer — sufficient for JSON-RPC and tool payloads. */
public final class Json {
    private Json() {}

    public static Object parse(String text) {
        int[] pos = {0};
        Object v = parseValue(text, pos);
        skipWs(text, pos);
        return v;
    }

    private static void skipWs(String s, int[] p) {
        while (p[0] < s.length() && Character.isWhitespace(s.charAt(p[0]))) p[0]++;
    }

    private static Object parseValue(String s, int[] p) {
        skipWs(s, p);
        if (p[0] >= s.length()) throw new IllegalArgumentException("Unexpected end of JSON");
        char c = s.charAt(p[0]);
        return switch (c) {
            case '{' -> parseObject(s, p);
            case '[' -> parseArray(s, p);
            case '"' -> parseString(s, p);
            case 't' -> { expect(s, p, "true"); yield Boolean.TRUE; }
            case 'f' -> { expect(s, p, "false"); yield Boolean.FALSE; }
            case 'n' -> { expect(s, p, "null"); yield null; }
            default -> parseNumber(s, p);
        };
    }

    private static void expect(String s, int[] p, String lit) {
        if (!s.startsWith(lit, p[0])) throw new IllegalArgumentException("Expected " + lit);
        p[0] += lit.length();
    }

    private static Map<String, Object> parseObject(String s, int[] p) {
        p[0]++; // {
        Map<String, Object> map = new LinkedHashMap<>();
        skipWs(s, p);
        if (p[0] < s.length() && s.charAt(p[0]) == '}') { p[0]++; return map; }
        while (true) {
            skipWs(s, p);
            String key = parseString(s, p);
            skipWs(s, p);
            if (p[0] >= s.length() || s.charAt(p[0]) != ':') throw new IllegalArgumentException("Expected ':'");
            p[0]++;
            map.put(key, parseValue(s, p));
            skipWs(s, p);
            if (p[0] < s.length() && s.charAt(p[0]) == ',') { p[0]++; continue; }
            if (p[0] < s.length() && s.charAt(p[0]) == '}') { p[0]++; break; }
            throw new IllegalArgumentException("Expected ',' or '}'");
        }
        return map;
    }

    private static List<Object> parseArray(String s, int[] p) {
        p[0]++; // [
        List<Object> list = new ArrayList<>();
        skipWs(s, p);
        if (p[0] < s.length() && s.charAt(p[0]) == ']') { p[0]++; return list; }
        while (true) {
            list.add(parseValue(s, p));
            skipWs(s, p);
            if (p[0] < s.length() && s.charAt(p[0]) == ',') { p[0]++; continue; }
            if (p[0] < s.length() && s.charAt(p[0]) == ']') { p[0]++; break; }
            throw new IllegalArgumentException("Expected ',' or ']'");
        }
        return list;
    }

    private static String parseString(String s, int[] p) {
        if (s.charAt(p[0]) != '"') throw new IllegalArgumentException("Expected string");
        p[0]++;
        StringBuilder sb = new StringBuilder();
        while (p[0] < s.length()) {
            char c = s.charAt(p[0]++);
            if (c == '"') return sb.toString();
            if (c == '\\') {
                if (p[0] >= s.length()) break;
                char e = s.charAt(p[0]++);
                switch (e) {
                    case '"' -> sb.append('"');
                    case '\\' -> sb.append('\\');
                    case '/' -> sb.append('/');
                    case 'b' -> sb.append('\b');
                    case 'f' -> sb.append('\f');
                    case 'n' -> sb.append('\n');
                    case 'r' -> sb.append('\r');
                    case 't' -> sb.append('\t');
                    case 'u' -> {
                        sb.append((char) Integer.parseInt(s.substring(p[0], p[0] + 4), 16));
                        p[0] += 4;
                    }
                    default -> sb.append(e);
                }
            } else sb.append(c);
        }
        throw new IllegalArgumentException("Unterminated string");
    }

    private static Number parseNumber(String s, int[] p) {
        int start = p[0];
        while (p[0] < s.length() && "+-0123456789.eE".indexOf(s.charAt(p[0])) >= 0) p[0]++;
        String num = s.substring(start, p[0]);
        try {
            if (num.contains(".") || num.contains("e") || num.contains("E")) return Double.parseDouble(num);
            return Long.parseLong(num);
        } catch (NumberFormatException e) { throw new IllegalArgumentException("Bad number: " + num); }
    }

    public static String stringify(Object v) {
        StringBuilder sb = new StringBuilder();
        write(v, sb);
        return sb.toString();
    }

    private static void write(Object v, StringBuilder sb) {
        if (v == null) sb.append("null");
        else if (v instanceof String str) writeString(str, sb);
        else if (v instanceof Number || v instanceof Boolean) sb.append(v);
        else if (v instanceof Map<?, ?> map) {
            sb.append('{');
            boolean first = true;
            for (Map.Entry<?, ?> e : map.entrySet()) {
                if (!first) sb.append(',');
                first = false;
                writeString(String.valueOf(e.getKey()), sb);
                sb.append(':'); write(e.getValue(), sb);
            }
            sb.append('}');
        } else if (v instanceof Iterable<?> it) {
            sb.append('[');
            boolean first = true;
            for (Object o : it) { if (!first) sb.append(','); first = false; write(o, sb); }
            sb.append(']');
        } else if (v.getClass().isArray()) {
            sb.append('[');
            int len = java.lang.reflect.Array.getLength(v);
            for (int i = 0; i < len; i++) { if (i > 0) sb.append(','); write(java.lang.reflect.Array.get(v, i), sb); }
            sb.append(']');
        } else {
            // Records: serialize via record components.
            try {
                var rc = v.getClass().getRecordComponents();
                if (rc != null) {
                    sb.append('{'); boolean first = true;
                    for (var comp : rc) {
                        if (!first) sb.append(','); first = false;
                        writeString(comp.getName(), sb); sb.append(':');
                        write(comp.getAccessor().invoke(v), sb);
                    }
                    sb.append('}'); return;
                }
            } catch (Exception ignored) {}
            writeString(String.valueOf(v), sb);
        }
    }

    private static void writeString(String s, StringBuilder sb) {
        sb.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> sb.append("\\\"");
                case '\\' -> sb.append("\\\\");
                case '\n' -> sb.append("\\n");
                case '\r' -> sb.append("\\r");
                case '\t' -> sb.append("\\t");
                case '\b' -> sb.append("\\b");
                case '\f' -> sb.append("\\f");
                default -> { if (c < 0x20) sb.append(String.format("\\u%04x", (int) c)); else sb.append(c); }
            }
        }
        sb.append('"');
    }

    @SuppressWarnings("unchecked")
    public static Map<String, Object> asObject(Object o) {
        return o instanceof Map<?, ?> ? (Map<String, Object>) o : Map.of();
    }
    public static String asString(Object o) { return o instanceof String s ? s : null; }
    public static Integer asInt(Object o) {
        if (o instanceof Number n) return n.intValue();
        if (o instanceof String s) { try { return Integer.parseInt(s.trim()); } catch (NumberFormatException ignored) {} }
        return null;
    }
}
