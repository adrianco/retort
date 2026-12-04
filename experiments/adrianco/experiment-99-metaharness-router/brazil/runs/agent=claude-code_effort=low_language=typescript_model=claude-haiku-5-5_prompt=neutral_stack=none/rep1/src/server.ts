/**
 * MCP server wiring. Tools validate inputs with zod at the boundary and
 * delegate to the pure query functions in queries.ts.
 */
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import type { SoccerData } from "./loader.js";
import { COMPETITIONS } from "./loader.js";
import * as q from "./queries.js";
import * as f from "./format.js";

const isoDate = z.string().regex(/^\d{4}-\d{2}-\d{2}$/, "Use YYYY-MM-DD").optional();
const season = z.number().int().min(1900).max(2100).optional();

export function createServer(data: SoccerData): McpServer {
  const server = new McpServer({ name: "brazilian-soccer-mcp", version: "1.0.0" });

  const text = (body: string) => ({ content: [{ type: "text" as const, text: body }] });

  server.registerTool(
    "find_matches",
    {
      description:
        "Find matches by team (home or away), optional opponent, competition (Brasileirão, Copa do Brasil, Libertadores), season and date range. Most recent first.",
      inputSchema: {
        team: z.string().optional(),
        opponent: z.string().optional(),
        competition: z.string().optional(),
        season,
        date_from: isoDate,
        date_to: isoDate,
        limit: z.number().int().min(1).max(200).optional(),
      },
    },
    async (a) => {
      const r = q.findMatches(data.matches, {
        team: a.team, opponent: a.opponent, competition: a.competition, season: a.season,
        dateFrom: a.date_from, dateTo: a.date_to, limit: a.limit,
      });
      return text(f.formatMatches(r.total, r.matches));
    },
  );

  server.registerTool(
    "team_record",
    {
      description:
        "Win/draw/loss record, goals for/against and win rate for a team, optionally filtered by season, competition and venue (home/away/any).",
      inputSchema: {
        team: z.string(),
        season,
        competition: z.string().optional(),
        venue: z.enum(["home", "away", "any"]).optional(),
      },
    },
    async (a) => {
      const rec = q.teamRecord(data.matches, a.team, {
        season: a.season, competition: a.competition, venue: a.venue,
      });
      if (!rec) return text(`No team matching "${a.team}" found in the dataset.`);
      const label = [a.season ?? "all seasons", a.competition ?? "all competitions", a.venue ?? "any venue"].join(", ");
      return text(f.formatTeamRecord(rec, label));
    },
  );

  server.registerTool(
    "head_to_head",
    {
      description: "Head-to-head record between two teams across all datasets, with most recent meetings.",
      inputSchema: { team_a: z.string(), team_b: z.string() },
    },
    async (a) => {
      const h = q.headToHead(data.matches, a.team_a, a.team_b);
      if (!h) return text(`Could not find two distinct teams matching "${a.team_a}" and "${a.team_b}".`);
      return text(f.formatHeadToHead(h));
    },
  );

  server.registerTool(
    "standings",
    {
      description: "League table for a season calculated from match results (3 pts win, 1 draw). Defaults to Brasileirão Série A.",
      inputSchema: {
        season: z.number().int().min(1900).max(2100),
        competition: z.string().optional(),
      },
    },
    async (a) => {
      const comp = a.competition ?? COMPETITIONS.brasileirao;
      const rows = q.standings(data.matches, { season: a.season, competition: comp });
      return text(f.formatStandings(rows, `${a.season} ${comp} standings`));
    },
  );

  server.registerTool(
    "match_stats",
    {
      description:
        "Aggregate match statistics: average goals per match, home/draw/away rates, and biggest wins. Filter by competition, season or team.",
      inputSchema: {
        competition: z.string().optional(),
        season,
        team: z.string().optional(),
        top_n: z.number().int().min(1).max(50).optional(),
      },
    },
    async (a) => {
      const s = q.matchStats(data.matches, {
        competition: a.competition, season: a.season, team: a.team, topN: a.top_n,
      });
      const title = [a.team, a.competition, a.season].filter(Boolean).join(", ") || "all matches";
      return text(f.formatMatchStats(s, title));
    },
  );

  server.registerTool(
    "search_players",
    {
      description:
        "Search FIFA player data by name, nationality, club, position or position group (forward, midfielder, defender, goalkeeper), with minimum overall; sorted by overall, potential or age.",
      inputSchema: {
        name: z.string().optional(),
        nationality: z.string().optional(),
        club: z.string().optional(),
        position: z.string().optional(),
        position_group: z.enum(["forward", "midfielder", "defender", "goalkeeper"]).optional(),
        min_overall: z.number().int().min(0).max(100).optional(),
        sort_by: z.enum(["overall", "potential", "age"]).optional(),
        limit: z.number().int().min(1).max(100).optional(),
      },
    },
    async (a) => {
      const all = q.searchPlayers(data.players, {
        name: a.name, nationality: a.nationality, club: a.club, position: a.position,
        positionGroup: a.position_group, minOverall: a.min_overall, sortBy: a.sort_by,
        limit: Number.MAX_SAFE_INTEGER,
      });
      const shown = all.slice(0, a.limit ?? 20);
      return text(f.formatPlayers(shown, all.length));
    },
  );

  server.registerTool(
    "club_summary",
    {
      description:
        "Clubs ranked by average FIFA overall rating, optionally restricted to players of one nationality (e.g. Brazil).",
      inputSchema: {
        nationality: z.string().optional(),
        min_count: z.number().int().min(1).optional(),
      },
    },
    async (a) => {
      const rows = q.clubSummary(data.players, { nationality: a.nationality, minCount: a.min_count });
      if (rows.length === 0) return text("No clubs found for those criteria.");
      const label = a.nationality ? ` (${a.nationality} players)` : "";
      const lines = rows.slice(0, 30).map(
        (r, i) => `${i + 1}. ${r.club}: ${r.players} players, avg overall ${r.averageOverall}`,
      );
      return text(`Clubs by average overall${label}:\n${lines.join("\n")}`);
    },
  );

  return server;
}
