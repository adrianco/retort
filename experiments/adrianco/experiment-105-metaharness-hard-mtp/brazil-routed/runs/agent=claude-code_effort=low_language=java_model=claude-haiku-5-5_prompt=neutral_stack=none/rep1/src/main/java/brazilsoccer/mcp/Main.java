package brazilsoccer.mcp;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

/**
 * Entry point. Usage: {@code java -jar brazilian-soccer-mcp.jar [dataDir]}; dataDir defaults to
 * {@code data/kaggle}. The MCP protocol runs on stdin/stdout; diagnostics go to stderr.
 */
public final class Main {

    private Main() {
    }

    public static void main(String[] args) throws Exception {
        Path dataDir = Path.of(args.length > 0 ? args[0] : "data/kaggle");
        long start = System.nanoTime();
        SoccerData data = SoccerData.load(dataDir);
        System.err.printf("Loaded %d matches and %d players from %s in %d ms%n", data.matches().size(),
                data.players().size(), dataDir, (System.nanoTime() - start) / 1_000_000);
        McpServer server = new McpServer(new Tools(new SoccerQueries(data)));
        // MCP messages are UTF-8 JSON; write them as UTF-8 regardless of the platform default.
        var out = new java.io.PrintStream(System.out, true, StandardCharsets.UTF_8);
        server.serve(new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8)), out);
    }
}
