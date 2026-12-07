/**
 * Entry point: loads the datasets and serves the MCP server over stdio.
 *
 * Usage: node dist/index.js [dataDir]
 */

import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { DataStore } from "./store.js";
import { QueryEngine } from "./query.js";
import { createServer } from "./server.js";

async function main(): Promise<void> {
  const dataDir = process.argv[2];
  const t0 = Date.now();
  const store = new DataStore(dataDir).load();
  const engine = new QueryEngine(store);
  const server = createServer(store, engine);

  console.error(
    `[brazilian-soccer-mcp] loaded ${store.matches.length} matches, ${store.players.length} players in ${Date.now() - t0}ms`
  );

  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error("[brazilian-soccer-mcp] serving on stdio");
}

main().catch((err) => {
  console.error("Fatal:", err);
  process.exit(1);
});