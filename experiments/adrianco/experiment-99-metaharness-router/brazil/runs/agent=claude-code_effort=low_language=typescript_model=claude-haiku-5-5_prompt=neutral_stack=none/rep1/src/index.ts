#!/usr/bin/env node
/** Entry point: loads datasets from SOCCER_DATA_DIR (default ./data/kaggle) and serves MCP over stdio. */
import process from "node:process";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { loadAll, DEFAULT_DATA_DIR } from "./loader.js";
import { createServer } from "./server.js";

async function main(): Promise<void> {
  const dir = process.env.SOCCER_DATA_DIR ?? DEFAULT_DATA_DIR;
  const data = loadAll(dir);
  // stdout is the MCP channel; log diagnostics to stderr only.
  console.error(`brazilian-soccer-mcp: loaded ${data.matches.length} matches, ${data.players.length} players from ${dir}`);
  await createServer(data).connect(new StdioServerTransport());
}

main().catch((err) => {
  console.error("Fatal:", err);
  process.exit(1);
});
