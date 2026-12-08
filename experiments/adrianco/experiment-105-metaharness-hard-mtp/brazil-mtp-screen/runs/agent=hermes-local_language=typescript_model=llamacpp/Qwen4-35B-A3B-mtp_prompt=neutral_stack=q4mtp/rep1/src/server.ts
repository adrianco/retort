#!/usr/bin/env node
/**
 * Brazilian Soccer MCP server.
 *
 * Exposes the Brazilian soccer knowledge graph (built from the CSV datasets
 * in data/kaggle/) as MCP tools over stdio. Designed to be connected to an
 * LLM that answers natural-language questions about Brazilian football.
 *
 * Run:  node dist/server.js [path-to-data-dir]
 * Env:  BRAZILIAN_SOCCER_DATA_DIR overrides the data directory.
 *
 * All diagnostic output goes to stderr; stdout carries only the JSON-RPC
 * protocol traffic, as required by the MCP stdio transport.
 */

import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';
import { DataStore } from './data.ts';
import {
  formatDataOverview,
  formatDatasetStats,
  formatDerbies,
  formatHeadToHead,
  formatMatchSearch,
  formatPlayerDetails,
  formatPlayerSearch,
  formatPlayerStats,
  formatRankings,
  formatRelegation,
  formatStandings,
  formatTeamCompetitions,
  formatTeamStats,
} from './format.ts';
import {
  derbyList,
  computeStandings,
  datasetStats,
  emptyClubMessage,
  findPlayersByName,
  headToHead,
  inferRelegation,
  playerStats,
  searchMatches,
  searchPlayers,
  teamCompetitions,
  teamRankings,
  teamStats,
  type RankingMetric,
} from './queries.ts';
import { resolveCompetitionFamily } from './normalize.ts';
import type { CompetitionFamily } from './types.ts';

/** Tool result helpers. */
const ok = (text: string) => ({ content: [{ type: 'text' as const, text }] });
const fail = (text: string) => ({ content: [{ type: 'text' as const, text }], isError: true });

const VALID_COMPETITIONS =
  'Brasileirao/Serie A, Copa do Brasil, Libertadores, Serie B, Serie C, or "all"';

/** Resolve a competition query string; returns an error result when unknown. */
function resolveFamily(
  input: string | undefined,
): { family: CompetitionFamily | 'all' } | { error: string } {
  const r = resolveCompetitionFamily(input ?? 'all');
  if (r === null) {
    return { error: `Unknown competition "${input}". Valid options: ${VALID_COMPETITIONS}.` };
  }
  return { family: r };
}

/** Build the MCP server with all tools registered against a loaded store. */
export function createServer(store: DataStore): McpServer {
  const server = new McpServer({
    name: 'brazilian-soccer-mcp',
    version: '1.0.0',
  });

  // ------------------------------------------------------------ data sources

  server.registerTool(
    'list_data_sources',
    {
      title: 'List data sources',
      description:
        'Overview of all datasets loaded by the server: file names, row counts, ' +
        'seasons covered, licenses and data-quality notes (missing results, team-name ' +
        'normalisation). Use this first to understand what data is available.',
      inputSchema: z.object({}),
    },
    async () => ok(formatDataOverview(store)),
  );

  // ----------------------------------------------------------- match queries

  server.registerTool(
    'search_matches',
    {
      title: 'Search matches',
      description:
        'Find matches by team (either side or a specific side), opponent, competition ' +
        '(Brasileirao/Serie A, Copa do Brasil, Libertadores, Serie B, Serie C), season, ' +
        'date range, round or stage. Examples: "matches Palmeiras played in 2023", ' +
        '"Flamengo vs Fluminense", "Copa do Brasil finals" (round 8), "derbies in 2023". ' +
        'Returns matches with date, score and competition.',
      inputSchema: z.object({
        team: z.string().optional().describe('Team involved on either side, e.g. "Palmeiras" or "Palmeiras-SP"'),
        home_team: z.string().optional().describe('Home team'),
        away_team: z.string().optional().describe('Away team'),
        opponent: z.string().optional().describe('Opposing team (use with team/home_team/away_team)'),
        competition: z.string().optional().describe(`Competition filter: ${VALID_COMPETITIONS}`),
        season: z.number().int().optional().describe('Season year, e.g. 2023'),
        date_from: z.string().optional().describe('Inclusive start date ISO YYYY-MM-DD'),
        date_to: z.string().optional().describe('Inclusive end date ISO YYYY-MM-DD'),
        round: z.string().optional().describe('Round number (Copa do Brasil final = round 8)'),
        stage: z.string().optional().describe('Libertadores stage, e.g. "final", "group stage"'),
        source: z.enum(['brasileirao', 'cup', 'libertadores', 'brfootball', 'historic'])
          .optional()
          .describe('Restrict to one source file: brasileirao, cup, libertadores, brfootball, historic'),
        derby_only: z.boolean().optional().describe('Only traditional rivalries (Fla-Flu, Gre-Nal, Clássico dos Milhões, Clássico Mineiro)'),
        limit: z.number().int().optional().describe('Max matches to return (default 50, max 500)'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition);
        if ('error' in fam) return fail(fam.error);
        const res = searchMatches(store, {
          team: args.team,
          homeTeam: args.home_team,
          awayTeam: args.away_team,
          opponent: args.opponent,
          family: fam.family,
          season: args.season ?? null,
          dateFrom: args.date_from ?? null,
          dateTo: args.date_to ?? null,
          source: args.source ?? null,
          round: args.round ?? null,
          stage: args.stage ?? null,
          derbyOnly: args.derby_only ?? false,
          limit: args.limit ?? 50,
        });
        return ok(formatMatchSearch(res));
      } catch (err) {
        return fail(`search_matches failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'head_to_head',
    {
      title: 'Head-to-head',
      description:
        'All matches between two teams plus a win/draw/loss summary. ' +
        'Example: "Compare Palmeiras and Santos head-to-head", ' +
        '"When did Flamengo last play Corinthians?" (see most recent meeting).',
      inputSchema: z.object({
        team_a: z.string().describe('First team'),
        team_b: z.string().describe('Second team'),
        competition: z.string().optional().describe(`Optional competition filter: ${VALID_COMPETITIONS}`),
        season: z.number().int().optional().describe('Optional season year'),
        date_from: z.string().optional(),
        date_to: z.string().optional(),
        limit: z.number().int().optional().describe('Max matches listed (default 100)'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition);
        if ('error' in fam) return fail(fam.error);
        const res = headToHead(
          store,
          args.team_a,
          args.team_b,
          {
            family: fam.family,
            season: args.season ?? null,
            dateFrom: args.date_from ?? null,
            dateTo: args.date_to ?? null,
          },
          args.limit ?? 100,
        );
        return ok(formatHeadToHead(res));
      } catch (err) {
        return fail(`head_to_head failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'list_derbies',
    {
      title: 'List derbies',
      description:
        'Traditional Brazilian rivalries tracked by the server, with the number of ' +
        'matches in the dataset. Use search_matches with derby_only=true for the matches.',
      inputSchema: z.object({}),
    },
    async () => ok(formatDerbies(derbyList(store))),
  );

  // ------------------------------------------------------------ team queries

  server.registerTool(
    'team_stats',
    {
      title: 'Team statistics',
      description:
        'Win/draw/loss record, goals for/against and win rate for a team, optionally ' +
        'limited to a season, competition or venue (home/away). ' +
        'Example: "What is Corinthians\' home record in 2022?" (venue=home, season=2022).',
      inputSchema: z.object({
        team: z.string().describe('Team name, any normalised variant'),
        season: z.number().int().optional().describe('Season year'),
        competition: z.string().optional().describe(`Competition filter: ${VALID_COMPETITIONS}`),
        venue: z.enum(['home', 'away', 'all']).optional().describe('Restrict to home or away matches'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition);
        if ('error' in fam) return fail(fam.error);
        const res = teamStats(store, args.team, {
          season: args.season ?? null,
          family: fam.family,
          venue: args.venue ?? 'all',
        });
        return ok(formatTeamStats(res));
      } catch (err) {
        return fail(`team_stats failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'team_competitions',
    {
      title: 'Team competitions',
      description:
        'Which competitions a team appeared in (Brasileirao, Copa do Brasil, Libertadores, ' +
        'Serie B/C), with per-competition records, seasons and source files. ' +
        'Example: "What competitions has Palmeiras played in?"',
      inputSchema: z.object({
        team: z.string().describe('Team name'),
      }),
    },
    async (args) => {
      try {
        return ok(formatTeamCompetitions(teamCompetitions(store, args.team)));
      } catch (err) {
        return fail(`team_competitions failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'standings',
    {
      title: 'League standings',
      description:
        'League table calculated from match results for a competition and season ' +
        '(3 points per win, tie-breakers: points, wins, goal difference, goals for). ' +
        'Example: "Who won the 2019 Brasileirão?" (competition=Brasileirao, season=2019).',
      inputSchema: z.object({
        competition: z.string().optional().describe(`Competition (default Brasileirao): ${VALID_COMPETITIONS}`),
        season: z.number().int().describe('Season year'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition ?? 'brasileirao');
        if ('error' in fam) return fail(fam.error);
        if (fam.family === 'all') {
          return fail('standings requires a specific competition (not "all").');
        }
        return ok(formatStandings(computeStandings(store, fam.family, args.season)));
      } catch (err) {
        return fail(`standings failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'relegations',
    {
      title: 'Inferred relegations',
      description:
        'Infer which teams likely went down in a season: the bottom 4 of the table that ' +
        'do not appear in the following season. Example: "Which teams were relegated in 2020?"',
      inputSchema: z.object({
        competition: z.string().optional().describe('Competition (default Brasileirao)'),
        season: z.number().int().describe('Season year to check'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition ?? 'brasileirao');
        if ('error' in fam) return fail(fam.error);
        if (fam.family === 'all') {
          return fail('relegations requires a specific competition (not "all").');
        }
        return ok(formatRelegation(inferRelegation(store, fam.family, args.season)));
      } catch (err) {
        return fail(`relegations failed: ${(err as Error).message}`);
      }
    },
  );

  // ---------------------------------------------------------- stats & ranks

  server.registerTool(
    'dataset_stats',
    {
      title: 'Dataset statistics',
      description:
        'Aggregate statistics: average goals per match, home/draw/away win rates, ' +
        'biggest victories, highest-scoring match; optionally compare several seasons. ' +
        'Examples: "average goals per match in the Brasileirão", "biggest wins in the dataset", ' +
        '"compare the 2018 and 2019 seasons".',
      inputSchema: z.object({
        competition: z.string().optional().describe(`Competition filter: ${VALID_COMPETITIONS}`),
        season: z.number().int().optional().describe('Season year'),
        compare_seasons: z.array(z.number().int()).optional().describe('Seasons to compare, e.g. [2018, 2019]'),
        top_n: z.number().int().optional().describe('How many biggest wins to show (default 10)'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition);
        if ('error' in fam) return fail(fam.error);
        const res = datasetStats(store, {
          family: fam.family,
          season: args.season ?? null,
          compareSeasons: args.compare_seasons ?? null,
          topN: args.top_n ?? 10,
        });
        return ok(formatDatasetStats(res));
      } catch (err) {
        return fail(`dataset_stats failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'team_rankings',
    {
      title: 'Team rankings',
      description:
        'Rank teams by a metric within a scope. Metrics: points, wins, draws, losses, ' +
        'goals_for, goals_against, goal_difference, win_rate, home_win_rate, away_win_rate, ' +
        'home_wins, away_wins. Examples: "Which team has the best away record?" ' +
        '(metric=away_win_rate, min_matches=10), "most goals in Serie A 2023" ' +
        '(metric=goals_for, competition=Brasileirao, season=2023).',
      inputSchema: z.object({
        metric: z.enum([
          'points', 'wins', 'draws', 'losses', 'goals_for', 'goals_against',
          'goal_difference', 'win_rate', 'home_win_rate', 'away_win_rate',
          'home_wins', 'away_wins',
        ]),
        competition: z.string().optional().describe(`Competition filter: ${VALID_COMPETITIONS}`),
        season: z.number().int().optional(),
        min_matches: z.number().int().optional().describe('Minimum matches played to qualify'),
        limit: z.number().int().optional().describe('Rows to return (default 10)'),
        brazilian_only: z.boolean().optional().describe('Only Brazilian clubs in Brazilian competitions (drops foreign Libertadores clubs)'),
      }),
    },
    async (args) => {
      try {
        const fam = resolveFamily(args.competition);
        if ('error' in fam) return fail(fam.error);
        const res = teamRankings(store, {
          metric: args.metric as RankingMetric,
          family: fam.family,
          season: args.season ?? null,
          minMatches: args.min_matches ?? 0,
          limit: args.limit ?? 10,
          brazilianOnly: args.brazilian_only ?? false,
        });
        return ok(formatRankings(res));
      } catch (err) {
        return fail(`team_rankings failed: ${(err as Error).message}`);
      }
    },
  );

  // ---------------------------------------------------------- player queries

  server.registerTool(
    'search_players',
    {
      title: 'Search players',
      description:
        'Search the FIFA player database by name, nationality, club, position or rating. ' +
        'Examples: "Who is Gabriel Barbosa?" (name), "top Brazilian players" ' +
        '(nationality=Brazil, sort_by=overall), "players at Cruzeiro" (club). ' +
        'Note: the FIFA extract only contains 8 Brazilian clubs (Bahia, Botafogo, ' +
        'Chapecoense, Ceará, Cruzeiro, Fluminense, Internacional, Santos).',
      inputSchema: z.object({
        name: z.string().optional().describe('Player name (substring, accent-insensitive)'),
        nationality: z.string().optional().describe('Nationality, e.g. "Brazil"'),
        club: z.string().optional().describe('Club name, e.g. "Cruzeiro"'),
        position: z.string().optional().describe('Exact position code, e.g. "ST", "GK", "LW"'),
        position_family: z.enum(['GK', 'DF', 'MF', 'FW']).optional().describe('Position group'),
        min_overall: z.number().int().optional(),
        min_potential: z.number().int().optional(),
        club_in_match_data: z.boolean().optional().describe('Only clubs that also appear in match data'),
        brazilian_clubs_only: z.boolean().optional().describe('Only clubs from Brazilian competitions'),
        sort_by: z.enum(['overall', 'potential', 'name', 'age', 'club']).optional(),
        limit: z.number().int().optional().describe('Default 25, max 500'),
      }),
    },
    async (args) => {
      try {
        const res = searchPlayers(store, {
          name: args.name ?? null,
          nationality: args.nationality ?? null,
          club: args.club ?? null,
          position: args.position ?? null,
          positionFamily: args.position_family ?? null,
          minOverall: args.min_overall ?? null,
          minPotential: args.min_potential ?? null,
          clubInMatchData: args.club_in_match_data ?? false,
          brazilianClubOnly: args.brazilian_clubs_only ?? false,
          sortBy: args.sort_by ?? null,
          limit: args.limit ?? 25,
        });
        let emptyMessage: string | undefined;
        if (res.total === 0 && args.club) {
          emptyMessage = emptyClubMessage(store, args.club);
        }
        return ok(formatPlayerSearch(res, emptyMessage));
      } catch (err) {
        return fail(`search_players failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'player_details',
    {
      title: 'Player details',
      description:
        'Full profile for a player by name: ratings, attributes, club, contract, ' +
        'physical data. Example: "Who is Neymar?" / "Tell me about Alisson".',
      inputSchema: z.object({
        name: z.string().describe('Player name (exact or substring)'),
      }),
    },
    async (args) => {
      try {
        const players = findPlayersByName(store, args.name);
        if (players.length === 0) {
          // Suggest candidates built from the longest name token.
          const tokens = args.name
            .split(/\s+/)
            .filter((t) => t.length > 3)
            .sort((a, b) => b.length - a.length);
          const suggestions: string[] = [];
          for (const t of tokens) {
            const cand = searchPlayers(store, { name: t, limit: 5 });
            for (const p of cand.players) {
              if (!suggestions.includes(p.name)) suggestions.push(p.name);
              if (suggestions.length >= 5) break;
            }
            if (suggestions.length >= 5) break;
          }
          const hint =
            suggestions.length > 0
              ? ` Did you mean: ${suggestions.join(', ')}?`
              : ' No close matches either — try search_players with a broader filter.';
          return ok(`No player found matching "${args.name}".${hint}`);
        }
        return ok(formatPlayerDetails(players));
      } catch (err) {
        return fail(`player_details failed: ${(err as Error).message}`);
      }
    },
  );

  server.registerTool(
    'player_stats',
    {
      title: 'Player statistics',
      description:
        'Aggregate player statistics with breakdowns by club and nationality. ' +
        'Example: "Brazilian players at Brazilian clubs" (nationality=Brazil, ' +
        'brazilian_clubs_only=true) shows counts and average ratings per club.',
      inputSchema: z.object({
        nationality: z.string().optional(),
        club: z.string().optional(),
        position_family: z.enum(['GK', 'DF', 'MF', 'FW']).optional(),
        min_overall: z.number().int().optional(),
        min_potential: z.number().int().optional(),
        brazilian_clubs_only: z.boolean().optional(),
        club_in_match_data: z.boolean().optional(),
      }),
    },
    async (args) => {
      try {
        const res = playerStats(store, {
          nationality: args.nationality ?? null,
          club: args.club ?? null,
          positionFamily: args.position_family ?? null,
          minOverall: args.min_overall ?? null,
          minPotential: args.min_potential ?? null,
          brazilianClubOnly: args.brazilian_clubs_only ?? false,
          clubInMatchData: args.club_in_match_data ?? false,
        });
        return ok(formatPlayerStats(res));
      } catch (err) {
        return fail(`player_stats failed: ${(err as Error).message}`);
      }
    },
  );

  return server;
}

// -------------------------------------------------------------------- main

async function main(): Promise<void> {
  const dataDir = process.argv[2];
  const t0 = Date.now();
  const store = new DataStore(dataDir);
  console.error(
    `[brazilian-soccer-mcp] loaded ${store.matches.length} match rows ` +
      `(${store.canonical.length} canonical), ${store.players.length} players ` +
      `in ${Date.now() - t0} ms`,
  );

  const server = createServer(store);
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error('[brazilian-soccer-mcp] serving on stdio');
}

const isMain =
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href;
if (isMain) {
  main().catch((err) => {
    console.error('[brazilian-soccer-mcp] fatal:', err);
    process.exit(1);
  });
}