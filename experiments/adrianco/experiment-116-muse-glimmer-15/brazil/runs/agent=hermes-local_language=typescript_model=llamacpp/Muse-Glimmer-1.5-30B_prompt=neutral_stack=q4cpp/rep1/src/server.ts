/**
 * Stdio MCP server entry point. Run: npm start
 * Data directory: $DATA_DIR or ./data/kaggle.
 */
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { createServer } from "./mcp.js";

const server = createServer();
await server.connect(new StdioServerTransport());
console.error("brazilian-soccer MCP server ready (stdio)");
