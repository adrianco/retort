/**
 * CLI front-end over the same query engine (handy for smoke tests without
 * an MCP client): node dist/src/cli.js <command> [args]
 *   matches <team> [--season N] [--competition X] [--limit N]
 *   h2h <a> <b>          stats <team> [--venue home|away] [--season N] [--competition X]
 *   standings <season> [--competition X]   players <name|...> [--nationality Brazil] [--club X]
 *   biggest [--competition X] [--limit N]  averages [--competition X] [--season N]
 *   info
 */
import { loadDataset } from "./data.js";
import { SoccerQuery } from "./query.js";

function flag(args: string[], name: string): string | undefined {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : undefined;
}

async function main(): Promise<void> {
  const [cmd, ...args] = process.argv.slice(2);
  const loaded = loadDataset(process.env.DATA_DIR ?? "data/kaggle");
  const q = new SoccerQuery(loaded.matches, loaded.players);
  const season = flag(args, "season") ? Number(flag(args, "season")) : undefined;
  switch (cmd) {
    case "matches": {
      const ms = q.searchMatches({ team: args[0], season, competition: flag(args, "competition"), limit: Number(flag(args, "limit") ?? 20) });
      console.log(`Found ${ms.length} matches`); ms.forEach((m) => console.log(`- ${q.formatMatch(m)}`)); break;
    }
    case "h2h": console.log(q.formatHeadToHead(args[0], args[1])); break;
    case "stats": console.log(q.formatTeamStats(q.teamStats(args[0], { venue: (flag(args, "venue") as "home" | "away" | "all" | undefined) ?? "all", season, competition: flag(args, "competition") }))); break;
    case "standings": console.log(q.formatStandings(flag(args, "competition") ?? "Brasileirão", Number(args[0]), Number(flag(args, "limit") ?? 20))); break;
    case "players": {
      const ps = q.searchPlayers({ name: args[0], nationality: flag(args, "nationality"), club: flag(args, "club"), limit: Number(flag(args, "limit") ?? 20) });
      ps.forEach((p) => console.log(`${p.name} - Overall: ${p.overall}, Position: ${p.position}, Club: ${p.club} (${p.nationality})`)); break;
    }
    case "biggest": q.biggestWins({ competition: flag(args, "competition"), limit: Number(flag(args, "limit") ?? 10) }).forEach((m) => console.log(`- ${q.formatMatch(m)}`)); break;
    case "averages": console.log(JSON.stringify(q.averageGoals(flag(args, "competition"), season), null, 2)); break;
    case "info": console.log(JSON.stringify({ matches: q.matches.length, players: q.players.length, files: loaded.filesLoaded, errors: loaded.errors, competitions: q.competitions() }, null, 2)); break;
    default:
      console.error("Usage: cli <matches|h2h|stats|standings|players|biggest|averages|info> ...");
      process.exit(1);
  }
}
void main();
