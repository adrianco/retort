/**
 * MCP server exposing the Brazilian soccer knowledge graph as tools.
 *
 * Uses the official @modelcontextprotocol/sdk McpServer over stdio.
 * Every QueryEngine method is surfaced as a tool with a zod input schema;
 * results are returned as JSON text content blocks (plus a short
 * human-readable summary line where useful).
 */

import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { QueryEngine } from "./query.js";
import type { DataStore } from "./store.js";
import type { Competition } from "./types.js";

const competitionEnum = z.enum(["brasileirao", "copa_do_brasil", "libertadores", "extended"]);

function jsonResult(value: unknown): { content: Array<{ type: "text"; text: string }> } {
  return { content: [{ type: "text", text: JSON.stringify(value, null, 2) }] };
}

function trimMatch(m: {
  date: string | null;
  time: string | null;
  season: number | null;
  homeTeam: string;
  awayTeam: string;
  homeGoals: number | null;
  awayGoals: number | null;
  competitionLabel?: string;
  competition: Competition;
  round?: string | null;
  stage?: string | null;
  venue?: string | null;
  sourceFile?: string;
}) {
  return {
    date: m.date,
    time: m.time,
    season: m.season,
    homeTeam: m.homeTeam,
    awayTeam: m.awayTeam,
    score: `${m.homeGoals ?? "?"}-${m.awayGoals ?? "?"}`,
    competition: m.competitionLabel ?? m.competition,
    round: m.round ?? undefined,
    stage: m.stage ?? undefined,
    venue: m.venue ?? undefined,
    source: m.sourceFile,
  };
}

export function createServer(store: DataStore, engine: QueryEngine): McpServer {
  const server = new McpServer({
    name: "brazilian-soccer-mcp",
    version: "1.0.0",
  });

  // ---- 1. Match queries --------------------------------------------------

  server.registerTool(
    "find_matches",
    {
      title: "Find matches",
      description:
        "Search matches across all datasets (Brasileirão, Copa do Brasil, Libertadores, extended stats, historic 2003-2019). " +
        "Filter by team (name variations handled), competition, season, and date range. Returns matches newest-first.",
      inputSchema: {
        team: z.string().optional().describe("Any team involved (home or away), e.g. 'Flamengo' or 'Palmeiras-SP'"),
        homeTeam: z.string().optional().describe("Require this team to be the home side"),
        awayTeam: z.string().optional().describe("Require this team to be the away side"),
        competition: competitionEnum.optional().describe("Competition filter; 'extended' covers the BR-Football dataset (Serie A/B/C, Copa do Brasil)"),
        season: z.number().int().optional().describe("Season year, e.g. 2023"),
        round: z.string().optional().describe("Round or stage filter, e.g. '8' for Copa do Brasil final round"),
        dateFrom: z.string().optional().describe("Inclusive start date (YYYY-MM-DD or DD/MM/YYYY)"),
        dateTo: z.string().optional().describe("Inclusive end date (YYYY-MM-DD or DD/MM/YYYY)"),
        limit: z.number().int().positive().optional().describe("Max matches to return (default 50)"),
      },
    },
    async (args) => {
      const matches = engine.findMatches({ ...args, limit: args.limit ?? 50 });
      return jsonResult({ count: matches.length, matches: matches.map(trimMatch) });
    }
  );

  server.registerTool(
    "last_meeting",
    {
      title: "Last meeting between two teams",
      description: "Find the most recent match between two specific teams (e.g. 'When did Flamengo last play Corinthians?').",
      inputSchema: {
        teamA: z.string(),
        teamB: z.string(),
      },
    },
    async ({ teamA, teamB }) => {
      const m = engine.lastMeeting(teamA, teamB);
      if (!m) return jsonResult({ found: false, message: `No match between ${teamA} and ${teamB} in the dataset.` });
      return jsonResult({ found: true, match: trimMatch(m) });
    }
  );

  server.registerTool(
    "head_to_head",
    {
      title: "Head-to-head record",
      description: "All matches and win/draw/loss totals between two teams, optionally restricted to a competition.",
      inputSchema: {
        teamA: z.string(),
        teamB: z.string(),
        competition: competitionEnum.optional(),
      },
    },
    async ({ teamA, teamB, competition }) => {
      const h2h = engine.headToHead(teamA, teamB, competition);
      return jsonResult({
        teamA,
        teamB,
        teamAWins: h2h.teamAWins,
        teamBWins: h2h.teamBWins,
        draws: h2h.draws,
        matches: h2h.matches.map(trimMatch),
      });
    }
  );

  // ---- 2. Team queries ---------------------------------------------------

  server.registerTool(
    "team_stats",
    {
      title: "Team statistics",
      description:
        "Win/draw/loss record, goals for/against and win rate for a team. Optionally restrict by season, competition, and venue (home/away).",
      inputSchema: {
        team: z.string(),
        season: z.number().int().optional(),
        competition: competitionEnum.optional(),
        venue: z.enum(["home", "away"]).optional(),
      },
    },
    async ({ team, season, competition, venue }) => {
      return jsonResult(engine.teamStats(team, { season, competition, venue }));
    }
  );

  server.registerTool(
    "top_scoring_teams",
    {
      title: "Top scoring teams",
      description: "Rank teams by goals scored in a competition (optionally a single season).",
      inputSchema: {
        competition: competitionEnum,
        season: z.number().int().optional(),
        limit: z.number().int().positive().optional(),
      },
    },
    async ({ competition, season, limit }) => {
      return jsonResult({ teams: engine.topScoringTeams(competition, season, limit ?? 10) });
    }
  );

  server.registerTool(
    "competitions_for_team",
    {
      title: "Competitions a team played in",
      description: "List every competition/tournament a team appears in across all match files.",
      inputSchema: { team: z.string() },
    },
    async ({ team }) => {
      return jsonResult({ team, competitions: engine.competitionsForTeam(team) });
    }
  );

  // ---- 3. Player queries ---------------------------------------------------

  server.registerTool(
    "find_players",
    {
      title: "Search FIFA player database",
      description:
        "Search the FIFA player dataset by name, nationality, club, position, or minimum overall rating. " +
        "Sort by overall/potential/name/age.",
      inputSchema: {
        name: z.string().optional().describe("Partial player name, e.g. 'Neymar'"),
        nationality: z.string().optional().describe("e.g. 'Brazil'"),
        club: z.string().optional().describe("Partial club name, e.g. 'Flamengo'"),
        position: z.string().optional().describe("e.g. 'ST', 'LW', 'GK', 'Forward'"),
        minOverall: z.number().int().optional(),
        sortBy: z.enum(["overall", "potential", "name", "age"]).optional(),
        limit: z.number().int().positive().optional(),
      },
    },
    async (args) => {
      const players = engine.findPlayers({ ...args, limit: args.limit ?? 25 });
      return jsonResult({
        count: players.length,
        players: players.map((p) => ({
          name: p.name,
          age: p.age,
          nationality: p.nationality,
          overall: p.overall,
          potential: p.potential,
          club: p.club,
          position: p.position,
          value: p.value,
        })),
      });
    }
  );

  server.registerTool(
    "players_by_club",
    {
      title: "Players grouped by club",
      description: "Aggregate FIFA player counts and average ratings per club, optionally filtered by nationality.",
      inputSchema: {
        nationality: z.string().optional(),
        minOverall: z.number().int().optional(),
        limit: z.number().int().positive().optional(),
      },
    },
    async ({ nationality, minOverall, limit }) => {
      return jsonResult({ clubs: engine.playersByClub({ nationality, minOverall }, limit ?? 20) });
    }
  );

  server.registerTool(
    "club_overview",
    {
      title: "Club overview (players + matches)",
      description:
        "Cross-dataset overview of a club: overall match record, competitions played, and top-rated FIFA players at that club.",
      inputSchema: { team: z.string() },
    },
    async ({ team }) => {
      const overview = engine.clubOverview(team);
      return jsonResult({
        team: overview.team,
        matchStats: overview.matchStats,
        competitions: overview.competitions,
        topPlayers: overview.topPlayers.map((p) => ({ name: p.name, overall: p.overall, position: p.position, age: p.age })),
      });
    }
  );

  // ---- 4. Competition queries ---------------------------------------------

  server.registerTool(
    "standings",
    {
      title: "League standings",
      description:
        "Compute a league table (3 pts win / 1 pt draw) from match results for a competition and season. " +
        "Default competition 'brasileirao' covers both the Brasileirão files.",
      inputSchema: {
        competition: competitionEnum.optional(),
        season: z.number().int().optional(),
      },
    },
    async ({ competition, season }) => {
      const table = engine.standings(competition ?? "brasileirao", season);
      return jsonResult({ competition: competition ?? "brasileirao", season: season ?? "all", table });
    }
  );

  server.registerTool(
    "list_seasons",
    {
      title: "List available seasons",
      description: "List season years present in the match data, optionally for one competition.",
      inputSchema: { competition: competitionEnum.optional() },
    },
    async ({ competition }) => {
      return jsonResult({ seasons: engine.listSeasons(competition) });
    }
  );

  // ---- 5. Statistical analysis ----------------------------------------------

  server.registerTool(
    "league_averages",
    {
      title: "Goals and results averages",
      description:
        "Average goals per match, home/away win rates and draw counts for a competition (optionally one season). " +
        "Answers questions like 'What's the average goals per match in the Brasileirão?'.",
      inputSchema: {
        competition: competitionEnum.optional(),
        season: z.number().int().optional(),
      },
    },
    async ({ competition, season }) => {
      return jsonResult(engine.leagueAverages(competition, season));
    }
  );

  server.registerTool(
    "biggest_wins",
    {
      title: "Biggest wins",
      description: "Matches with the largest goal margin, optionally filtered by competition and season.",
      inputSchema: {
        competition: competitionEnum.optional(),
        season: z.number().int().optional(),
        limit: z.number().int().positive().optional(),
      },
    },
    async ({ competition, season, limit }) => {
      const wins = engine.biggestWins(competition, season, limit ?? 10);
      return jsonResult({ wins: wins.map(trimMatch) });
    }
  );

  server.registerTool(
    "best_home_record",
    {
      title: "Best home records",
      description: "Rank teams by home points-per-match (minimum 5 home matches).",
      inputSchema: { limit: z.number().int().positive().optional() },
    },
    async ({ limit }) => {
      return jsonResult({ teams: engine.bestHomeRecord(limit ?? 10) });
    }
  );

  // ---- Meta -----------------------------------------------------------------

  server.registerTool(
    "dataset_info",
    {
      title: "Dataset info",
      description: "Loaded dataset coverage: record counts per source file, available competitions, seasons and team count.",
      inputSchema: {},
    },
    async () => {
      return jsonResult({
        files: store.loadStats,
        totals: { matches: store.matches.length, players: store.players.length, teams: store.listKnownTeams().length },
        competitions: ["brasileirao", "copa_do_brasil", "libertadores", "extended"],
        seasons: engine.listSeasons(),
      });
    }
  );

  return server;
}