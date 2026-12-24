package com.brazil.mcp;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

/** Entry point: loads data/kaggle (or --data-dir) and serves MCP over stdio. Logs go to stderr only. */
public final class Main {
    public static void main(String[] args) throws IOException {
        Path dir = Path.of("data/kaggle");
        for (int i = 0; i < args.length; i++) {
            if ("--data-dir".equals(args[i]) && i + 1 < args.length) dir = Path.of(args[++i]);
            else if ("--help".equals(args[i]) || "-h".equals(args[i])) {
                System.out.println("Usage: java -jar brazilian-soccer-mcp.jar [--data-dir <dir>]");
                return;
            }
        }
        DataLoader loader = new DataLoader();
        if (!loader.hasAllFiles(dir)) {
            System.err.println("Warning: not all 6 CSV files found in " + dir);
        }
        DataLoader.SoccerData data = loader.load(dir);
        System.err.println("Loaded " + data.matches().size() + " deduplicated matches and "
            + data.players().size() + " players from " + dir);
        new McpServer(new QueryService(data)).serve(
            new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8)),
            new PrintWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8), true));
    }
}
