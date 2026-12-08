#!/usr/bin/env node
/**
 * Brazilian Soccer MCP Server.
 *
 * Exposes the knowledge graph built from the six Kaggle datasets in
 * data/kaggle/ over the Model Context Protocol (stdio transport):
 *
 *   - 14 tools covering match, team, player, competition and statistical
 *     queries plus a natural-language `answer_question` router
 *   - 3 resources (dataset overview, competitions, teams)
 *   - 3 prompts (season review, head-to-head report, player report)
 *
 * Usage:
 *   node dist/src/server.js            # stdio server (MCP clients)
 *   BRAZILIAN_SOCCER_DATA_DIR=... node dist/src/server.js
 */

import { pathToFileURL } from 'node:url';
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';
import { COMPETITION_NAMES, datasetInfo, loadDataStore, type DataStore } from './datastore.js';
import { answerQuestion } from './nlrouter.js';
import {
  biggestWins,
  clubPlayerSummary,
  competitionsForTeam,
  derbyMatches,
  headToHead,
  leagueStats,
  searchMatches,
  searchPlayers,
  standings,
  teamRankings,
  teamStats,
  venueRecords,
} from './queries.js';
import {
  formatBiggestWins,
  formatClubSummary,
  formatCompetitionsForTeam,
  formatDatasetInfo,
  formatHeadToHead,
  formatLeagueStats,
  formatMatchList,
  formatPlayerSearch,
  formatRankings,
  formatStandings,
  formatTeamStats,
  resolveCompetition,
} from './format.js';
import type { CompetitionId } from './types.js';

const COMPETITION_VALUES = Object.keys(COMPETITION_NAMES) as Array<CompetitionId>;

const competitionSchema = z
  .string()
  .optional()
  .describe(
    'Competition filter: "brasileirao" / "serie a" / "serie b" / "serie c" / "copa do brasil" / "libertadores". Omit for all competitions.',
  );

/** Resolve a loose competition string to an id; returns an error message when unknown-but-nonempty. */
function parseCompetition(value: string | undefined): { id?: CompetitionId; error?: string } {
  if (!value) return {};
  const id = resolveCompetition(value);
  if (!id) {
    return {
      error: `Unknown competition "${value}". Known values: ${COMPETITION_VALUES.join(', ')} (loose names like "brasileirao", "serie a", "copa do brasil", "libertadores" also work).`,
    };
  }
  return { id };
}

function jsonBlock(data: unknown): string {
  return '\n```json\n' + JSON.stringify(data, null, 2) + '\n```';
}

function ok(text: string) {
  return { content: [{ type: 'text' as const, text }] };
}

function fail(message: string) {
  return { content: [{ type: 'text' as const, text: message }], isError: true };
}

/**
 * Build the MCP server with all tools/resources/prompts registered against
 * the given data store. Exported for testing (the stdio entry point calls
 * this with a freshly loaded store).
 */
export function createServer(store: DataStore = loadDataStore()): McpServer {
  const server = new McpServer({
    name: 'brazilian-soccer-mcp',
    version: '1.0.0',
  });

  // ------------------------------------------------------------------ tools

  server.registerTool(
    'search_matches',
    {
      title: 'Search matches',
      description:
        'Search the de-duplicated match database (Brasileirão Série A/B/C, Copa do Brasil, Copa Libertadores, 2003-2023). Filter by team (any spelling — names are normalized), home/away team, competition, season, and date range. Returns matches newest-first with formatted lines.',
      inputSchema: {
        team: z.string().optional().describe('Any team involved (home or away), e.g. "Flamengo", "Palmeiras-SP", "Sport Club Corinthians Paulista".'),
        homeTeam: z.string().optional().describe('Home team only.'),
        awayTeam: z.string().optional().describe('Away team only.'),
        competition: competitionSchema,
        season: z.number().int().min(2000).max(2030).optional().describe('Season year, e.g. 2019.'),
        dateFrom: z.string().optional().describe('Inclusive start date, YYYY-MM-DD.'),
        dateTo: z.string().optional().describe('Inclusive end date, YYYY-MM-DD.'),
        limit: z.number().int().min(1).max(500).optional().describe('Max matches to return (default 50).'),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const result = searchMatches(store, {
        team: args.team,
        homeTeam: args.homeTeam,
        awayTeam: args.awayTeam,
        competitionId: comp.id,
        season: args.season,
        dateFrom: args.dateFrom,
        dateTo: args.dateTo,
        limit: args.limit,
      });
      const text =
        formatMatchList(store, result) +
        jsonBlock({ totalMatched: result.totalMatched, returned: result.returned, note: result.note });
      return ok(text);
    },
  );

  server.registerTool(
    'head_to_head',
    {
      title: 'Head-to-head record',
      description:
        'Compare two teams: all matches between them in the dataset, win/draw/loss counts from each side, total goals, and the most recent meetings. Team names are normalized, so "Flamengo-RJ", "CR Flamengo" etc. all resolve.',
      inputSchema: {
        teamA: z.string().describe('First team, e.g. "Flamengo".'),
        teamB: z.string().describe('Second team, e.g. "Fluminense".'),
        competition: competitionSchema,
        limit: z.number().int().min(1).max(500).optional().describe('Max meetings to list (default 50).'),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const h2h = headToHead(store, args.teamA, args.teamB, { competitionId: comp.id, limit: args.limit });
      if ('error' in h2h) {
        return fail(h2h.error + (h2h.suggestions && h2h.suggestions.length > 0 ? ` Did you mean: ${h2h.suggestions.join(', ')}?` : ''));
      }
      return ok(formatHeadToHead(store, h2h, 20) + jsonBlock({ teamA: h2h.teamA, teamB: h2h.teamB, totalMatches: h2h.totalMatches, aWins: h2h.aWins, bWins: h2h.bWins, draws: h2h.draws, goalsA: h2h.goalsA, goalsB: h2h.goalsB }));
    },
  );

  server.registerTool(
    'team_stats',
    {
      title: 'Team statistics',
      description:
        'Win/draw/loss record, goals for/against, points, win rate and recent form for a team, optionally restricted to a season, competition, or venue (home/away).',
      inputSchema: {
        team: z.string().describe('Team name in any dataset spelling.'),
        season: z.number().int().min(2000).max(2030).optional(),
        competition: competitionSchema,
        venue: z.enum(['home', 'away', 'all']).optional().describe('Restrict to home or away matches (default all).'),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const stats = teamStats(store, args.team, { season: args.season, competitionId: comp.id, venue: args.venue ?? 'all' });
      if ('error' in stats) {
        return fail(stats.error + (stats.suggestions && stats.suggestions.length > 0 ? ` Did you mean: ${stats.suggestions.join(', ')}?` : ''));
      }
      return ok(formatTeamStats(stats) + jsonBlock(stats));
    },
  );

  server.registerTool(
    'competitions_for_team',
    {
      title: "Team's competitions",
      description: 'List every competition (and season span) a team appears in across all match files — e.g. "What competitions has Palmeiras played in?".',
      inputSchema: {
        team: z.string().describe('Team name in any dataset spelling.'),
      },
    },
    (args) => {
      const comps = competitionsForTeam(store, args.team);
      if ('error' in comps) return fail(comps.error);
      return ok(formatCompetitionsForTeam(comps) + jsonBlock(comps));
    },
  );

  server.registerTool(
    'standings',
    {
      title: 'League standings',
      description:
        'Compute a league table for a season from match results (3 points per win, sorted by points then goal difference). Marks the champion; optionally marks the computed relegation zone (bottom 4). Matches with unknown scores are excluded and reported.',
      inputSchema: {
        season: z.number().int().min(2000).max(2030).describe('Season year, e.g. 2019.'),
        competition: competitionSchema,
        markRelegation: z.boolean().optional().describe('Also mark the bottom 4 teams as the computed relegation zone.'),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const st = standings(store, args.season, comp.id ?? 'brasileirao-serie-a', { markRelegation: args.markRelegation });
      if ('error' in st) return fail(st.error);
      return ok(formatStandings(st) + jsonBlock(st));
    },
  );

  server.registerTool(
    'team_rankings',
    {
      title: 'Team rankings',
      description: 'Rank teams in a competition/season by points, goals for, goals against, wins or goal difference — e.g. "Which team scored the most goals in Serie A 2019?".',
      inputSchema: {
        competition: competitionSchema,
        season: z.number().int().min(2000).max(2030).optional().describe('Defaults to the most recent season with data.'),
        metric: z.enum(['points', 'goalsFor', 'goalsAgainst', 'wins', 'goalDiff']).optional().describe('Default: goalsFor.'),
        limit: z.number().int().min(1).max(50).optional(),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const competitionId = comp.id ?? 'brasileirao-serie-a';
      let season = args.season;
      if (season === undefined) {
        let max: number | undefined;
        for (const m of store.matchesByCompetition.get(competitionId) ?? []) {
          if (m.season !== null && (max === undefined || m.season > max)) max = m.season;
        }
        if (max === undefined) return fail(`No data for ${COMPETITION_NAMES[competitionId]}.`);
        season = max;
      }
      const rk = teamRankings(store, competitionId, season, args.metric ?? 'goalsFor', args.limit ?? 10);
      if ('error' in rk) return fail(rk.error);
      return ok(formatRankings(rk) + jsonBlock(rk));
    },
  );

  server.registerTool(
    'league_stats',
    {
      title: 'League statistics',
      description:
        'Aggregate statistics: total matches, goals, average goals per match, home/draw/away win rates, and the highest-scoring match. Filter by competition, season and/or date range.',
      inputSchema: {
        competition: competitionSchema,
        season: z.number().int().min(2000).max(2030).optional(),
        dateFrom: z.string().optional(),
        dateTo: z.string().optional(),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const stats = leagueStats(store, { competitionId: comp.id, season: args.season, dateFrom: args.dateFrom, dateTo: args.dateTo });
      return ok(formatLeagueStats(stats) + jsonBlock(stats));
    },
  );

  server.registerTool(
    'biggest_wins',
    {
      title: 'Biggest wins',
      description: 'Matches with the largest goal margins (optionally per competition/season), e.g. "Show me the biggest wins in the dataset".',
      inputSchema: {
        competition: competitionSchema,
        season: z.number().int().min(2000).max(2030).optional(),
        limit: z.number().int().min(1).max(100).optional(),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const wins = biggestWins(store, { competitionId: comp.id, season: args.season, limit: args.limit ?? 10 });
      return ok(formatBiggestWins(wins) + jsonBlock(wins));
    },
  );

  server.registerTool(
    'venue_records',
    {
      title: 'Best home/away records',
      description: 'Rank teams by win rate at home or away (minimum matches threshold), e.g. "Which team has the best away record?".',
      inputSchema: {
        venue: z.enum(['home', 'away']),
        minPlayed: z.number().int().min(1).optional().describe('Minimum venue matches required (default 10).'),
        season: z.number().int().min(2000).max(2030).optional(),
        competition: competitionSchema,
        limit: z.number().int().min(1).max(100).optional(),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const rows = venueRecords(store, args.venue, { minPlayed: args.minPlayed ?? 10, limit: args.limit ?? 10, season: args.season, competitionId: comp.id });
      const text =
        `Best ${args.venue} records (min ${args.minPlayed ?? 10} ${args.venue} matches):\n` +
        rows.map((r, i) => `${i + 1}. ${r.team} - ${(r.record.winRate * 100).toFixed(1)}% (${r.record.wins}W ${r.record.draws}D ${r.record.losses}L, GF ${r.record.goalsFor} / GA ${r.record.goalsAgainst})`).join('\n');
      return ok(text + jsonBlock(rows));
    },
  );

  server.registerTool(
    'search_players',
    {
      title: 'Search players',
      description:
        'Search the FIFA player database (18,207 players, FIFA 2019 snapshot): filter by name, nationality, club, position, age and rating; sort and limit. Brazilian clubs present: Grêmio, Santos, Cruzeiro, Internacional, Botafogo, Fluminense, Bahia, Sport Club do Recife, Ceará Sporting Club, América FC (Minas Gerais), ...',
      inputSchema: {
        name: z.string().optional().describe('Substring of the player name, e.g. "Neymar".'),
        nationality: z.string().optional().describe('Nationality, e.g. "Brazil" or "Brazilian".'),
        club: z.string().optional().describe('Club name, e.g. "Grêmio", "Santos", "Paris Saint-Germain".'),
        position: z.string().optional().describe('Position code (ST, GK, CB, ...) or group (Forward, Midfielder, Defender, Goalkeeper).'),
        minOverall: z.number().int().min(0).max(99).optional(),
        minPotential: z.number().int().min(0).max(99).optional(),
        minAge: z.number().int().min(10).max(60).optional(),
        maxAge: z.number().int().min(10).max(60).optional(),
        sortBy: z.enum(['overall', 'potential', 'name', 'age', 'club']).optional().describe('Default: overall.'),
        order: z.enum(['asc', 'desc']).optional().describe('Default: desc.'),
        limit: z.number().int().min(1).max(500).optional().describe('Default 25.'),
      },
    },
    (args) => {
      const result = searchPlayers(store, {
        name: args.name,
        nationality: args.nationality,
        club: args.club,
        position: args.position,
        minOverall: args.minOverall,
        minPotential: args.minPotential,
        minAge: args.minAge,
        maxAge: args.maxAge,
        sortBy: args.sortBy,
        order: args.order,
        limit: args.limit,
      });
      return ok(`Players matched: ${result.totalMatched}${result.note ? ` (showing ${result.returned})` : ''}\n\n${formatPlayerSearch(result)}` + jsonBlock(result.players));
    },
  );

  server.registerTool(
    'club_player_summary',
    {
      title: 'Players per club',
      description:
        'Aggregate player counts and average ratings per club — e.g. "Brazilian players at Brazilian clubs". brazilianClubsOnly keeps only clubs that appear in the Brazilian match data.',
      inputSchema: {
        nationality: z.string().optional().describe('Filter players by nationality, e.g. "Brazil".'),
        brazilianClubsOnly: z.boolean().optional().describe('Only include clubs present in the Brazilian match datasets.'),
        limit: z.number().int().min(1).max(200).optional(),
      },
    },
    (args) => {
      const rows = clubPlayerSummary(store, { nationality: args.nationality, brazilianClubsOnly: args.brazilianClubsOnly, limit: args.limit ?? 30 });
      return ok(formatClubSummary(rows) + jsonBlock(rows));
    },
  );

  server.registerTool(
    'find_derbies',
    {
      title: 'Derby matches',
      description:
        'Matches between traditional Brazilian rivals (Fla-Flu, Grenal, Clássico dos Milhões, Clássico Mineiro, ...), optionally for a season/competition.',
      inputSchema: {
        season: z.number().int().min(2000).max(2030).optional(),
        competition: competitionSchema,
        limit: z.number().int().min(1).max(100).optional().describe('Matches per derby (default 10).'),
      },
    },
    (args) => {
      const comp = parseCompetition(args.competition);
      if (comp.error) return fail(comp.error);
      const derbies = derbyMatches(store, { season: args.season, competitionId: comp.id, limit: args.limit ?? 10 });
      const text = derbies
        .map((d) => `${d.derby} (${d.matches.length} matches shown):\n` + d.matches.map((m) => `  ${m.date ?? 'date unknown'}: ${store.teamDisplayNames.get(m.homeTeamKey)} ${m.homeGoals ?? '?'}-${m.awayGoals ?? '?'} ${store.teamDisplayNames.get(m.awayTeamKey)}`).join('\n'))
        .join('\n\n');
      return ok(text || 'No derby matches found for that filter.');
    },
  );

  server.registerTool(
    'dataset_info',
    {
      title: 'Dataset overview',
      description: 'Overview of the underlying datasets: files, row counts, seasons, date ranges, and data-quality notes.',
      inputSchema: {},
    },
    () => {
      const info = datasetInfo(store);
      return ok(formatDatasetInfo(info) + jsonBlock(info));
    },
  );

  server.registerTool(
    'answer_question',
    {
      title: 'Answer a natural-language question',
      description:
        'Ask a free-form question about Brazilian soccer (players, teams, matches, competitions, statistics). The question is routed to the appropriate query and answered with formatted text plus an explanation of the routing decision. Prefer the structured tools when the answer is already known to be structured.',
      inputSchema: {
        question: z.string().describe('The natural-language question, e.g. "Who won the 2019 Brasileirao?".'),
      },
    },
    (args) => {
      const answer = answerQuestion(store, args.question);
      return ok(answer.text + `\n\n[routed via: ${answer.route} — ${answer.explanation}]`);
    },
  );

  // -------------------------------------------------------------- resources

  server.registerResource(
    'datasets',
    'soccer://datasets',
    { title: 'Dataset overview', description: 'The six source datasets, row counts, seasons and data-quality notes.', mimeType: 'application/json' },
    () => ({
      contents: [{ uri: 'soccer://datasets', mimeType: 'application/json', text: JSON.stringify(datasetInfo(store), null, 2) }],
    }),
  );

  server.registerResource(
    'competitions',
    'soccer://competitions',
    { title: 'Competitions', description: 'All competitions in the knowledge graph with match counts and season coverage.', mimeType: 'application/json' },
    () => {
      const comps = COMPETITION_VALUES.map((id) => {
        const pool = store.matchesByCompetition.get(id) ?? [];
        const seasons = [...new Set(pool.map((m) => m.season).filter((s): s is number => s !== null))].sort((a, b) => a - b);
        const dates = pool.map((m) => m.date).filter((d): d is string => d !== null).sort();
        return {
          id,
          name: COMPETITION_NAMES[id],
          matches: pool.length,
          seasons: seasons.length > 0 ? { from: seasons[0], to: seasons[seasons.length - 1] } : null,
          dateRange: dates.length > 0 ? { from: dates[0], to: dates[dates.length - 1] } : null,
        };
      });
      return {
        contents: [{ uri: 'soccer://competitions', mimeType: 'application/json', text: JSON.stringify(comps, null, 2) }],
      };
    },
  );

  server.registerResource(
    'teams',
    'soccer://teams',
    { title: 'Teams', description: 'Every team in the match data with its canonical key, display name and match count.', mimeType: 'application/json' },
    () => {
      const teams = [...store.matchesByTeam.entries()]
        .map(([key, list]) => ({ key, display: store.teamDisplayNames.get(key) ?? key, matches: list.length }))
        .sort((a, b) => b.matches - a.matches);
      return {
        contents: [{ uri: 'soccer://teams', mimeType: 'application/json', text: JSON.stringify(teams, null, 2) }],
      };
    },
  );

  // ---------------------------------------------------------------- prompts

  server.registerPrompt(
    'season_review',
    {
      title: 'Season review',
      description: 'Produce a full review of a Brasileirão season: final standings, aggregate stats and the biggest wins.',
      argsSchema: {
        season: z.string().describe('Season year, e.g. "2019".'),
        competition: z.string().optional().describe('Competition (default: Brasileirão Série A).'),
      },
    },
    ({ season, competition }) => ({
      messages: [
        {
          role: 'user' as const,
          content: {
            type: 'text' as const,
            text:
              `Write a season review of the ${competition ?? 'Brasileirão Série A'} ${season} season using the brazilian-soccer tools.\n\n` +
              `1. Call standings for season ${season}${competition ? ` and competition "${competition}"` : ''} to get the final table and champion.\n` +
              `2. Call league_stats for the same season/competition for goals per match and home/away win rates.\n` +
              `3. Call biggest_wins for the season to highlight the biggest results.\n` +
              `4. Finish with a short narrative: champion, relegation zone (computed), top attack, and any surprising numbers.`,
          },
        },
      ],
    }),
  );

  server.registerPrompt(
    'head_to_head_report',
    {
      title: 'Head-to-head report',
      description: 'Compare two teams: recent meetings, all-time record in the dataset, and current-season form.',
      argsSchema: {
        teamA: z.string().describe('First team, e.g. "Flamengo".'),
        teamB: z.string().describe('Second team, e.g. "Fluminense".'),
        competition: z.string().optional().describe('Optional competition filter.'),
      },
    },
    ({ teamA, teamB, competition }) => ({
      messages: [
        {
          role: 'user' as const,
          content: {
            type: 'text' as const,
            text:
              `Write a head-to-head report for ${teamA} vs ${teamB}${competition ? ` in the ${competition}` : ''}.\n\n` +
              `1. Call head_to_head for the two teams${competition ? ` (competition "${competition}")` : ''} — report total meetings, wins each, draws, goals, and the most recent meetings.\n` +
              `2. Call team_stats for each team (most recent season available) to describe current form.\n` +
              `3. Summarize who has the edge and why, based only on the data returned.`,
          },
        },
      ],
    }),
  );

  server.registerPrompt(
    'player_report',
    {
      title: 'Player report',
      description: 'Find and profile players matching criteria (nationality, club, position, ratings).',
      argsSchema: {
        criteria: z.string().describe('Free-form criteria, e.g. "Brazilian forwards with overall >= 85" or "players at Grêmio".'),
      },
    },
    ({ criteria }) => ({
      messages: [
        {
          role: 'user' as const,
          content: {
            type: 'text' as const,
            text:
              `Find players matching: ${criteria}.\n\n` +
              `1. Translate the criteria into search_players arguments (name, nationality, club, position, minOverall, minPotential, age bounds) and call the tool.\n` +
              `2. If the criteria involve clubs, also call club_player_summary to show how many players each club has.\n` +
              `3. Present the top matches as a short ranked list with name, position, club, overall and potential. Note when a club is absent from the FIFA 2019 snapshot.`,
          },
        },
      ],
    }),
  );

  return server;
}

async function main(): Promise<void> {
  const store = loadDataStore();
  const server = createServer(store);
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error(
    `brazilian-soccer-mcp ready: ${store.matches.length} matches, ${store.players.length} players, ${store.matchesByTeam.size} teams (loaded in ${store.loadTimeMs}ms)`,
  );
}

const invokedDirectly =
  process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href;
if (invokedDirectly) {
  main().catch((err) => {
    console.error('Fatal:', err);
    process.exit(1);
  });
}