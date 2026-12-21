import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { z } from "zod";
import { loadAll } from "./loaders.js";
import { SoccerStore } from "./store.js";
import { answerQuestion, fmtHeadToHead, fmtMatch, fmtPlayer, fmtStandings, fmtTeamStats } from "./format.js";

export function createServer(dataDir: string): McpServer {
  const { matches, players, sources } = loadAll(dataDir);
  const store = new SoccerStore(matches, players);
  const server = new McpServer({ name: "brazilian-soccer", version: "1.0.0" });
  const text = (t: string) => ({ content: [{ type: "text" as const, text: t }] });

  server.registerTool("ask", { description: "Answer a natural-language question about Brazilian soccer (matches, teams, players, standings, stats).", inputSchema: { question: z.string() } },
    async ({ question }) => text(answerQuestion(store, question)));
  server.registerTool("search_matches", { description: "Search matches by team, opponent, competition, season, date range.", inputSchema: { team: z.string().optional(), opponent: z.string().optional(), competition: z.string().optional(), season: z.number().optional(), from: z.string().optional(), to: z.string().optional(), limit: z.number().optional() } },
    async (a) => text(store.searchMatches({ ...a, sort: "desc" }).map(fmtMatch).join("\n") || "No matches found."));
  server.registerTool("head_to_head", { description: "Head-to-head record between two teams.", inputSchema: { team_a: z.string(), team_b: z.string(), competition: z.string().optional(), season: z.number().optional() } },
    async ({ team_a, team_b, ...rest }) => text(fmtHeadToHead(team_a, team_b, store.headToHead(team_a, team_b, rest))));
  server.registerTool("last_match", { description: "Most recent match between two teams.", inputSchema: { team_a: z.string(), team_b: z.string() } },
    async ({ team_a, team_b }) => { const m = store.lastMatchBetween(team_a, team_b); return text(m ? fmtMatch(m) : `No matches between ${team_a} and ${team_b}.`); });
  server.registerTool("team_stats", { description: "Win/draw/loss and goals for a team, optionally by competition, season, venue.", inputSchema: { team: z.string(), competition: z.string().optional(), season: z.number().optional(), venue: z.enum(["home", "away", "all"]).optional() } },
    async ({ team, ...rest }) => text(fmtTeamStats(store.teamStats(team, rest))));
  server.registerTool("standings", { description: "Calculated league standings for a competition and season.", inputSchema: { competition: z.string(), season: z.number() } },
    async ({ competition, season }) => { const r = store.standings(competition, season); return text(r.length ? fmtStandings(competition, season, r) : `No data for ${competition} ${season}.`); });
  server.registerTool("search_players", { description: "Search FIFA players by name, nationality, club, position, position group, minimum overall.", inputSchema: { name: z.string().optional(), nationality: z.string().optional(), club: z.string().optional(), position: z.string().optional(), position_group: z.enum(["goalkeeper", "defender", "midfielder", "forward"]).optional(), min_overall: z.number().optional(), limit: z.number().optional() } },
    async (a) => text(store.searchPlayers({ ...a, positionGroup: a.position_group, minOverall: a.min_overall }).map(fmtPlayer).join("\n") || "No players found."));
  server.registerTool("biggest_wins", { description: "Largest-margin victories, optionally filtered.", inputSchema: { competition: z.string().optional(), season: z.number().optional(), limit: z.number().optional() } },
    async (a) => text(store.biggestWins(a).map((m, i) => `${i + 1}. ${fmtMatch(m)}`).join("\n") || "No matches found."));
  server.registerTool("competition_stats", { description: "Aggregate stats: matches, goals, averages, win rates.", inputSchema: { competition: z.string().optional(), season: z.number().optional() } },
    async (a) => { const s = store.competitionStats(a.competition, a.season); return text(JSON.stringify(s, null, 2)); });
  server.registerTool("dataset_info", { description: "Counts of loaded matches/players and source files.", inputSchema: {} },
    async () => text(`Matches: ${matches.length}\nPlayers: ${players.length}\nSources (${sources.length}):\n${sources.join("\n")}\nTeams: ${store.teams.length}`));
  return server;
}

export async function main(): Promise<void> {
  const dataDir = process.env.DATA_DIR ?? "data/kaggle";
  const server = createServer(dataDir);
  await server.connect(new StdioServerTransport());
  console.error(`brazilian-soccer MCP server running (data: ${dataDir})`);
}
