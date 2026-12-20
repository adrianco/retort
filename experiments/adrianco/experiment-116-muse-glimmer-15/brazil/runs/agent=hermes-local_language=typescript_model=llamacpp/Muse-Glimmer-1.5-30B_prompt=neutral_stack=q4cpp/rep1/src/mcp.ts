/**
 * MCP server (stdio) exposing the SoccerQuery engine as tools.
 * Run: npm run build && node dist/src/server.js   (data dir: DATA_DIR env
 * or ./data/kaggle by default). Tools return text + structured JSON.
 */
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { z } from "zod";
import { loadDataset } from "./data.js";
import { SoccerQuery } from "./query.js";

export function createQuery(dataDir = process.env.DATA_DIR ?? "data/kaggle"): SoccerQuery {
  const loaded = loadDataset(dataDir);
  return new SoccerQuery(loaded.matches, loaded.players);
}

function textResult(payload: unknown): { content: Array<{ type: "text"; text: string }>; structuredContent?: Record<string, unknown> } {
  const text = typeof payload === "string" ? payload : JSON.stringify(payload, null, 2);
  return {
    content: [{ type: "text", text }],
    ...(typeof payload === "object" && payload !== null ? { structuredContent: payload as Record<string, unknown> } : {}),
  };
}

const seasonArg = z.number().int().optional();
const limitArg = z.number().int().min(1).max(500).default(20);

export function createServer(query?: SoccerQuery): McpServer {
  const q = query ?? (() => {
    const loaded = loadDataset(process.env.DATA_DIR ?? "data/kaggle");
    return new SoccerQuery(loaded.matches, loaded.players);
  })();
  const server = new McpServer({ name: "brazilian-soccer", version: "1.0.0" });

  server.registerTool("search_matches", {
    description: "Find matches by team, competition, season, date range, round or stage.",
    inputSchema: {
      team: z.string().optional(), home_team: z.string().optional(), away_team: z.string().optional(),
      competition: z.string().optional(), season: seasonArg, from: z.string().optional(), to: z.string().optional(),
      round: z.number().int().optional(), stage: z.string().optional(), limit: limitArg, offset: z.number().int().min(0).default(0),
    },
  }, async (args) => textResult({
    count: q.searchMatches(args).length,
    matches: q.searchMatches(args).map((m) => q.formatMatch(m)),
  }));

  server.registerTool("head_to_head", {
    description: "Matches between two teams (either orientation) plus win/draw summary.",
    inputSchema: { team_a: z.string(), team_b: z.string(), competition: z.string().optional(), season: seasonArg, limit: limitArg },
  }, async ({ team_a, team_b, ...rest }) => {
    const h = q.headToHead(team_a, team_b, rest);
    return textResult({ aWins: h.aWins, bWins: h.bWins, draws: h.draws, aGoals: h.aGoals, bGoals: h.bGoals, matches: h.matches.map((m) => q.formatMatch(m)) });
  });

  server.registerTool("team_stats", {
    description: "Wins/draws/losses, goals and win rate for a team, optionally home/away, competition, season.",
    inputSchema: { team: z.string(), competition: z.string().optional(), season: seasonArg, venue: z.enum(["home", "away", "all"]).default("all") },
  }, async (args) => textResult(q.teamStats(args.team, args)));

  server.registerTool("standings", {
    description: "League standings calculated from match results (3 pts win, 1 draw), tie-break GD then GF.",
    inputSchema: { competition: z.string().default("Brasileirão"), season: z.number().int(), limit: limitArg },
  }, async ({ competition, season, limit }) => textResult({ competition, season, standings: q.standings(competition, season, limit) }));

  server.registerTool("search_players", {
    description: "Search FIFA player data by name, nationality, club, position/position group, minimum overall.",
    inputSchema: { name: z.string().optional(), nationality: z.string().optional(), club: z.string().optional(), position: z.string().optional(), position_group: z.enum(["goalkeeper", "defender", "midfielder", "forward"]).optional(), min_overall: z.number().int().optional(), limit: limitArg },
  }, async (args) => textResult({ players: q.searchPlayers({ ...args, positionGroup: args.position_group, minOverall: args.min_overall }).map((p) => ({ name: p.name, nationality: p.nationality, club: p.club, position: p.position, overall: p.overall, potential: p.potential, age: p.age, jerseyNumber: p.jerseyNumber })) }));

  server.registerTool("top_players", {
    description: "Highest-rated players, optionally filtered by nationality or club.",
    inputSchema: { nationality: z.string().optional(), club: z.string().optional(), limit: limitArg },
  }, async (args) => textResult(q.topPlayers(args).map((p) => ({ name: p.name, overall: p.overall, position: p.position, club: p.club, nationality: p.nationality }))));

  server.registerTool("biggest_wins", {
    description: "Largest-margin victories in the dataset, optionally filtered.",
    inputSchema: { competition: z.string().optional(), season: seasonArg, limit: limitArg },
  }, async (args) => textResult(q.biggestWins(args).map((m) => q.formatMatch(m))));

  server.registerTool("average_goals", {
    description: "Goals per match and home/draw/away win rates for a competition/season.",
    inputSchema: { competition: z.string().optional(), season: seasonArg },
  }, async (args) => textResult(q.averageGoals(args.competition, args.season)));

  server.registerTool("best_team", {
    description: "Team with the best home or away win rate (min. 3 matches).",
    inputSchema: { competition: z.string().optional(), season: seasonArg, venue: z.enum(["home", "away"]).default("home") },
  }, async (args) => textResult(q.bestTeam(args) ?? { error: "No team with at least 3 matches" }));

  server.registerTool("competitions_for_team", {
    description: "Competitions a team appears in and match counts per competition.",
    inputSchema: { team: z.string() },
  }, async ({ team }) => textResult(q.competitionsForTeam(team)));

  server.registerTool("derbies", {
    description: "Matches between traditional Brazilian rival pairs, optionally filtered by season.",
    inputSchema: { season: seasonArg, competition: z.string().optional(), from: z.string().optional(), to: z.string().optional() },
  }, async (args) => textResult(q.derbies(args).map((m) => q.formatMatch(m))));

  server.registerTool("compare_seasons", {
    description: "Compare competitions across seasons: match count, goals/match, home win rate, champion.",
    inputSchema: { competition: z.string(), seasons: z.array(z.number().int()).min(1) },
  }, async ({ competition, seasons }) => textResult(q.compareSeasons(competition, seasons)));

  server.registerTool("dataset_info", {
    description: "Counts, competitions, seasons and sources actually loaded.",
    inputSchema: {},
  }, async () => textResult({ matches: q.matches.length, players: q.players.length, competitions: q.competitions(), seasons: q.seasons(), sources: [...new Set(q.matches.map((m) => m.source))] }));
  return server;
}

async function main(): Promise<void> {
  const server = createServer();
  await server.connect(new StdioServerTransport());
  console.error("brazilian-soccer MCP server ready (stdio)");
}

if (import.meta.url === `file://${process.argv[1]}`) { void main(); }
