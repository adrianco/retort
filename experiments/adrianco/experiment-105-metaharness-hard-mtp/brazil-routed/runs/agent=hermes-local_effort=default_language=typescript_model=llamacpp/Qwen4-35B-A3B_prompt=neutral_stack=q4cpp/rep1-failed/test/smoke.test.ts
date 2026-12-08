import { test } from "node:test";
import assert from "node:assert/strict";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { InMemoryTransport } from "@modelcontextprotocol/sdk/inMemory.js";
import { makeSmoke } from "../src/smoke.ts";

test("mcp roundtrip", async () => {
  const [ct, st] = InMemoryTransport.createLinkedPair();
  const server = makeSmoke();
  await server.connect(st);
  const client = new Client({ name: "t", version: "0.0.0" });
  await client.connect(ct);
  const tools = await client.listTools();
  assert.equal(tools.tools.length, 1);
  const res = await client.callTool({ name: "echo", arguments: { text: "hi", n: 3 } });
  const out = res.content as Array<{ type: string; text?: string }>;
  assert.equal(out[0]?.text, "hi:3");
  await client.close(); await server.close();
});
