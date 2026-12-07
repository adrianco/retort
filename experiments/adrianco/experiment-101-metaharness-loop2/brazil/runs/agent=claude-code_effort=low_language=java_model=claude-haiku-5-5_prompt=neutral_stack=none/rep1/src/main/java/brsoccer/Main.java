package brsoccer;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

/**
 * Entry point: loads the datasets and serves MCP over stdin/stdout.
 *
 * <p>Usage: {@code java -jar brazilian-soccer-mcp.jar [dataDir]}. The data directory defaults to
 * the {@code BRSOCCER_DATA_DIR} environment variable, then to {@code data/kaggle}.
 */
public final class Main {

    private Main() {
    }

    public static void main(String[] args) throws IOException {
        String dir = args.length > 0 ? args[0]
                : System.getenv().getOrDefault("BRSOCCER_DATA_DIR", "data/kaggle");
        Repository repo;
        try {
            repo = Repository.load(Path.of(dir));
        } catch (IOException | RuntimeException e) {
            System.err.println("Failed to load data from " + dir + ": " + e);
            System.exit(1);
            return;
        }
        System.err.println("brazilian-soccer-mcp: loaded " + repo.matches().size() + " matches and "
                + repo.players().size() + " players from " + dir);

        McpServer server = new McpServer(new Tools(new QueryService(repo)));
        try (BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
             BufferedWriter out = new BufferedWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8))) {
            String line;
            while ((line = in.readLine()) != null) {
                if (line.isBlank()) {
                    continue;
                }
                String reply = server.handle(line);
                if (reply != null) {
                    out.write(reply);
                    out.write('\n');
                    out.flush();
                }
            }
        }
    }
}
