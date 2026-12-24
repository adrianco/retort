import { SoccerData } from "./data";
import { answerQuestion } from "./query";
import { fmtMatch, fmtPlayer, fmtStats, fmtStanding, textResult, errorResult, j } from "./format";
import { readFileSync } from "node:fs";
import { join } from "node:path";

export interface ToolDef { name: string; description: string; inputSchema: Record<string, unknown>; }

const S = (type: string, extra: Record<string, unknown> = {}) => ({ type, ...extra });
const STR = { type: "string" as const };
const INT = { type: "number" as const };

export const TOOLS: ToolDef[] = [
  { name: "search_matches", description: "Search matches by team, competition, season, date range, round or stage. team+team2 = head-to-head.", inputSchema: { type: "object", properties: { team: STR, team2: STR, home_team: STR, away_team: STR, competition: STR, season: INT, from: STR, to: STR, round: INT, stage: STR, limit: INT, offset: INT } } },
  { name: "head_to_head", description: "Head-to-head record between two teams (wins, draws, goals, match list).", inputSchema: { type: "object", properties: { team_a: STR, team_b: STR }, required: ["team_a", "team_b"] } },
  { name: "team_stats", description: "Wins/draws/losses, goals, win rate for a team, optionally by competition/season and home/away only.", inputSchema: { type: "object", properties: { team: STR, competition: STR, season: INT, home_only: { type: "boolean" }, away_only: { type: "boolean" } }, required: ["team"] } },
  { name: "standings", description: "Calculated league standings for a competition and season (single-source to avoid double counting).", inputSchema: { type: "object", properties: { competition: STR, season: INT }, required: ["season"] } },
  { name: "competition_stats", description: "Aggregate stats: matches, goals, average goals per match, home/away win rates.", inputSchema: { type: "object", properties: { competition: STR, season: INT } } },
  { name: "biggest_wins", description: "Largest goal-margin victories, optionally filtered by competition/season.", inputSchema: { type: "object", properties: { competition: STR, season: INT, limit: INT } } },
  { name: "best_record", description: "Teams with best home or away record (min 10 matches on that side).", inputSchema: { type: "object", properties: { side: { type: "string", enum: ["home", "away"] }, min_matches: INT } } },
  { name: "most_goals", description: "Teams that scored the most goals in a competition (and season).", inputSchema: { type: "object", properties: { competition: STR, season: INT }, required: ["competition"] } },
  { name: "competitions_for_team", description: "Competitions a team has played in, with match counts.", inputSchema: { type: "object", properties: { team: STR }, required: ["team"] } },
  { name: "derbies", description: "Matches between traditional rival pairs, optionally by season.", inputSchema: { type: "object", properties: { season: INT, from: STR, to: STR, limit: INT } } },
  { name: "last_match", description: "Most recent match for a team, or between two teams.", inputSchema: { type: "object", properties: { team: STR, team2: STR }, required: ["team"] } },
  { name: "search_players", description: "Search FIFA players by name, nationality, club, position and/or minimum overall.", inputSchema: { type: "object", properties: { name: STR, nationality: STR, club: STR, position: STR, min_overall: INT, limit: INT } } },
  { name: "top_brazilian_players", description: "Highest-rated Brazilian players in the FIFA dataset.", inputSchema: { type: "object", properties: { limit: INT } } },
  { name: "players_by_club", description: "Players at a club, sorted by overall rating.", inputSchema: { type: "object", properties: { club: STR, limit: INT }, required: ["club"] } },
  { name: "forwards_by_club", description: "Forwards (attacking positions) at a club.", inputSchema: { type: "object", properties: { club: STR }, required: ["club"] } },
  { name: "brazilian_players_at_brazilian_clubs", description: "Brazilian players at Brazilian clubs, grouped by club with average rating.", inputSchema: { type: "object", properties: {} } },
  { name: "dataset_info", description: "Row counts per source file and totals.", inputSchema: { type: "object", properties: {} } },
  { name: "query", description: "Answer a natural-language question about Brazilian soccer (e.g. 'Who won the 2019 Brasileirão?').", inputSchema: { type: "object", properties: { question: STR }, required: ["question"] } },
];

export function callTool(data: SoccerData, name: string, args: Record<string, unknown> = {}) {
  try {
    switch (name) {
      case "search_matches": {
        const rows = data.searchMatches({ team: args.team as string | undefined, team2: args.team2 as string | undefined,
          homeTeam: args.home_team as string | undefined, awayTeam: args.away_team as string | undefined,
          competition: args.competition as string | undefined, season: args.season as number | undefined,
          from: args.from as string | undefined, to: args.to as string | undefined,
          round: args.round as number | undefined, stage: args.stage as string | undefined,
          limit: args.limit as number | undefined, offset: args.offset as number | undefined });
        return textResult(rows.map(fmtMatch).join("\n") || "No matches found.", rows);
      }
      case "head_to_head": {
        const h = data.headToHead(String(args.team_a), String(args.team_b));
        return textResult(`${args.team_a} vs ${args.team_b}: ${h.matches.length} matches, ${args.team_a} ${h.winsA} wins, ${args.team_b} ${h.winsB} wins, ${h.draws} draws, goals ${h.goalsA}-${h.goalsB}\n` + h.matches.slice(-20).map(fmtMatch).join("\n"), h);
      }
      case "team_stats": {
        const s = data.teamStats(String(args.team), { competition: args.competition as string | undefined, season: args.season as number | undefined, homeOnly: !!args.home_only, awayOnly: !!args.away_only });
        return textResult(fmtStats(s), s);
      }
      case "standings": {
        const rows = data.standings(String(args.competition ?? "Brasileirão"), Number(args.season));
        return textResult(rows.length ? fmtStanding(rows) : "No standings available for this competition/season.", rows);
      }
      case "competition_stats": { const s = data.competitionStats(args.competition as string | undefined, args.season as number | undefined); return textResult(j(s), s); }
      case "biggest_wins": { const rows = data.biggestWins({ competition: args.competition as string | undefined, season: args.season as number | undefined, limit: args.limit as number | undefined }); return textResult(rows.map(fmtMatch).join("\n"), rows); }
      case "best_record": { const rows = data.bestRecord((args.side as "home" | "away") ?? "home", args.min_matches as number | undefined); return textResult(rows.map(fmtStats).join("\n"), rows); }
      case "most_goals": { const rows = data.mostGoals(String(args.competition), args.season as number | undefined); return textResult(rows.map(fmtStats).join("\n"), rows); }
      case "competitions_for_team": { const rows = data.competitionsForTeam(String(args.team)); return textResult(rows.map(r => `${r.competition}: ${r.matches}`).join("\n"), rows); }
      case "derbies": { const rows = data.derbies({ season: args.season as number | undefined, from: args.from as string | undefined, to: args.to as string | undefined, limit: args.limit as number | undefined }); return textResult(rows.map(fmtMatch).join("\n"), rows); }
      case "last_match": { const m = data.lastMatch(String(args.team), args.team2 as string | undefined); return m ? textResult(fmtMatch(m), m) : textResult("No match found.", null); }
      case "search_players": {
        const rows = data.searchPlayers({ name: args.name as string | undefined, nationality: args.nationality as string | undefined, club: args.club as string | undefined, position: args.position as string | undefined, minOverall: args.min_overall as number | undefined, limit: args.limit as number | undefined });
        return textResult(rows.map(fmtPlayer).join("\n") || "No players found.", rows);
      }
      case "top_brazilian_players": { const rows = data.topBrazilian((args.limit as number | undefined) ?? 10); return textResult(rows.map((p, i) => `${i + 1}. ${fmtPlayer(p)}`).join("\n"), rows); }
      case "players_by_club": { const rows = data.playersByClub(String(args.club), (args.limit as number | undefined) ?? 20); return textResult(rows.map(fmtPlayer).join("\n"), rows); }
      case "forwards_by_club": { const rows = data.forwards(String(args.club)); return textResult(rows.map(fmtPlayer).join("\n"), rows); }
      case "brazilian_players_at_brazilian_clubs": { const rows = data.brazilianAtBrazilianClubs(); return textResult(rows.map(r => `${r.club}: ${r.players} players (avg rating ${r.avgOverall})`).join("\n"), rows); }
      case "dataset_info": { const c = data.counts(); return textResult(j(c), c); }
      case "query": { const r = answerQuestion(data, String(args.question ?? "")); return textResult(r.text, r.data); }
      default: return errorResult(`Unknown tool: ${name}`);
    }
  } catch (e) { return errorResult(e instanceof Error ? e.message : String(e)); }
}

/** MCP JSON-RPC 2.0 over stdio: initialize / ping / tools/list / tools/call (+ notifications). */
export function handleMessage(data: SoccerData, msg: Record<string, unknown>): Record<string, unknown> | null {
  const id = msg.id;
  if (msg.method === "initialize") {
    let pkg = { name: "brazilian-soccer-mcp", version: "1.0.0" };
    try { pkg = JSON.parse(readFileSync(join(process.cwd(), "package.json"), "utf-8")); } catch { /* defaults */ }
    return { jsonrpc: "2.0", id, result: { protocolVersion: (msg.params as any)?.protocolVersion ?? "2024-11-05", capabilities: { tools: {} }, serverInfo: { name: pkg.name, version: pkg.version } } };
  }
  if (typeof id !== "number" && typeof id !== "string") return null; // notification
  switch (msg.method) {
    case "ping": return { jsonrpc: "2.0", id, result: {} };
    case "tools/list": return { jsonrpc: "2.0", id, result: { tools: TOOLS } };
    case "tools/call": {
      const p = msg.params as { name?: string; arguments?: Record<string, unknown> };
      if (!p?.name) return { jsonrpc: "2.0", id, error: { code: -32602, message: "tools/call requires params.name" } };
      return { jsonrpc: "2.0", id, result: callTool(data, p.name, p.arguments ?? {}) };
    }
    default: return { jsonrpc: "2.0", id, error: { code: -32601, message: `Method not found: ${msg.method}` } };
  }
}

export function startServer(dataDir?: string): void {
  const data = SoccerData.load(dataDir);
  const write = (obj: Record<string, unknown>) => process.stdout.write(JSON.stringify(obj) + "\n");
  let buf = "";
  process.stdin.setEncoding("utf-8");
  process.stdin.on("data", chunk => {
    buf += chunk;
    let idx: number;
    while ((idx = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, idx).trim(); buf = buf.slice(idx + 1);
      if (!line) continue;
      try {
        const resp = handleMessage(data, JSON.parse(line));
        if (resp) write(resp);
      } catch (e) {
        write({ jsonrpc: "2.0", id: null, error: { code: -32700, message: `Parse error: ${e instanceof Error ? e.message : e}` } });
      }
    }
  });
}
