import { createInterface } from "node:readline";
import {
  searchMatches,
  statistics,
  searchPlayers,
  type Query,
} from "./soccer.js";

const string = { type: "string" };
const choice = (...values: string[]) => ({ ...string, enum: values });
const paging = {
  limit: { type: "integer", minimum: 1, maximum: 100, default: 20 },
  offset: { type: "integer", minimum: 0 },
};
const filters = {
  team: string,
  opponent: string,
  season: { type: "integer" },
  competition: {
    ...string,
    description:
      "Brasileirão (Serie A), Serie B, Serie C, Copa do Brasil or Libertadores",
  },
  venue: choice("home", "away"),
  from: string,
  to: string,
  stage: {
    ...string,
    description: "Stage name such as final, or round number as text",
  },
  derby: { type: "boolean" },
  source: choice("league", "history", "cup", "libertadores", "extended"),
};
type Field = {
  type: string;
  enum?: string[];
  minimum?: number;
  maximum?: number;
};
function tool(
  name: string,
  description: string,
  fields: Record<string, Field>,
  run: (q: Query) => unknown,
) {
  return {
    name,
    description,
    inputSchema: {
      type: "object",
      properties: { ...fields, ...paging } as Record<string, Field>,
      additionalProperties: false,
    },
    run,
  };
}
const tools = [
  tool(
    "matches",
    "Search fixtures, results and brackets, newest first. Use team and opponent for both directions. Dates inclusive YYYY-MM-DD or DD/MM/YYYY. Source selects raw rows. Otherwise overlapping results are merged. Null scores and empty dates are unknown. Derby covers selected traditional rivalries.",
    { ...filters, sort: choice("latest", "oldest", "margin") },
    searchMatches,
  ),
  tool(
    "statistics",
    "Team records, head-to-head (team vs opponent), trends and standings. For league standings specify season and competition without team. Group by team by default. Points then wins, goal difference and goals scored. Only scored fixtures count. Percentages 0-100. Dataset may be incomplete, especially 2023. No individual goal events or official sanctions. Use group competition for team participation.",
    {
      ...filters,
      group: choice("team", "season", "competition", "venue"),
      sort: choice("points", "goals", "winRate"),
    },
    statistics,
  ),
  tool(
    "players",
    "FIFA snapshot sorted by overall rating. Partial name and club, country such as Brazil, position code or forward. Use attributes=true for all skills. Combine club with matches team to explore relationships. Missing clubs do not imply empty real rosters.",
    {
      name: string,
      club: string,
      nationality: string,
      position: string,
      attributes: { type: "boolean" },
    },
    searchPlayers,
  ),
];
function call(name: string, args: Record<string, unknown>) {
  try {
    const target = tools.find((t) => t.name === name);
    if (!target) throw Error("Unknown tool");
    if (!args || typeof args !== "object" || Array.isArray(args))
      throw Error("Expected arguments object");
    for (const [key, value] of Object.entries(args)) {
      const fields = target.inputSchema.properties,
        f = fields[key];
      if (
        !Object.hasOwn(fields, key) ||
        (f.type === "integer"
          ? !Number.isSafeInteger(value)
          : typeof value !== f.type) ||
        (f.enum && !f.enum.includes(String(value))) ||
        Number(value) < (f.minimum ?? -Infinity) ||
        Number(value) > (f.maximum ?? Infinity)
      )
        throw Error("Invalid " + key);
    }
    return {
      content: [{ type: "text", text: JSON.stringify(target.run(args)) }],
    };
  } catch (e) {
    return { isError: true, content: [{ type: "text", text: String(e) }] };
  }
}
const versions = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
for await (const line of createInterface({ input: process.stdin })) {
  let id: unknown = null;
  function respond(payload: object) {
    console.log(JSON.stringify({ jsonrpc: "2.0", id, ...payload }));
  }
  try {
    const request = JSON.parse(line);
    if (request?.jsonrpc !== "2.0" || typeof request.method !== "string") {
      respond({ error: { code: -32600, message: "Invalid request" } });
      continue;
    }
    if (request.id === undefined) continue;
    id = request.id;
    const p = request.params ?? {};
    switch (request.method) {
      case "initialize":
        respond({
          result: {
            protocolVersion: versions.includes(p.protocolVersion)
              ? p.protocolVersion
              : versions[0],
            capabilities: { tools: {} },
            serverInfo: { name: "brazilian-soccer", version: "1.0.0" },
          },
        });
        break;
      case "ping":
        respond({ result: {} });
        break;
      case "tools/list":
        respond({ result: { tools } });
        break;
      case "tools/call":
        respond({ result: call(p.name, p.arguments ?? {}) });
        break;
      default:
        respond({ error: { code: -32601, message: "Method not found" } });
    }
  } catch {
    respond({ error: { code: -32700, message: "Parse error" } });
  }
}
