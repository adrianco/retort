import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";

export function makeSmoke(): McpServer {
  const server = new McpServer({ name: "smoke", version: "0.0.0" });
  server.registerTool("echo", {
    description: "echo",
    inputSchema: { text: z.string(), n: z.number().int().optional() },
  }, async ({ text, n }) => ({ content: [{ type: "text", text: `${text}:${n ?? 0}` }] }));
  return server;
}
