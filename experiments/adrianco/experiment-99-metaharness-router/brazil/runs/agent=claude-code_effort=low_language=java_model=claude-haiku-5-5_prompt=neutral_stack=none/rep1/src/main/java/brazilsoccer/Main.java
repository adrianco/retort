package brazilsoccer;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

/**
 * Entry point. Usage: {@code java -jar brazilian-soccer-mcp.jar [dataDir]}
 * where dataDir defaults to {@code data/kaggle}. Speaks MCP over stdin/stdout;
 * diagnostics go to stderr so they never corrupt the protocol stream.
 */
public final class Main {

    public static void main(String[] args) throws IOException {
        Path dir = Path.of(args.length > 0 ? args[0] : "data/kaggle");
        long start = System.nanoTime();
        Dataset data = DataLoader.load(dir);
        System.err.printf("Loaded %d matches and %d players from %s in %d ms%n",
                data.matches().size(), data.players().size(), dir,
                (System.nanoTime() - start) / 1_000_000);

        McpServer server = new McpServer(new McpTools(data));
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        PrintWriter out = new PrintWriter(new java.io.OutputStreamWriter(System.out, StandardCharsets.UTF_8), true);
        server.run(in, out);
    }
}
