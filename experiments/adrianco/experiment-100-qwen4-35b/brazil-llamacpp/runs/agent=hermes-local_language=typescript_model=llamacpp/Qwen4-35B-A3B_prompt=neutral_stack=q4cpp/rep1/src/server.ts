/**
 * MCP server definition.
 *
 * Exposes the Brazilian soccer knowledge graph as MCP tools (query actions)
 * and resources (readable catalog entries). Every tool returns a
 * human-readable text report in the style shown by the specification, so an
 * LLM can relay answers directly.
 *
 * Tool inventory
 * --------------
 *  list_datasets          catalog of the six CSV datasets
 *  search_matches         find matches by team/opponent/competition/season/dates
 *  head_to_head           record between two clubs
 *  last_meeting           most recent match between two clubs
 *  team_stats             W/D/L, goals, win rate (venue/season/competition)
 *  team_ranking           rank teams by points/goals/wins in a slice
 *  team_competitions      which competitions a club appears in
 *  team_form              recent results (W/D/L form string)
 *  get_standings          computed league table for a competition+season
 *  search_players         FIFA player search (name/nationality/club/position)
 *  get_player             single player card
 *  brazilians_at_clubs    Brazilian players grouped by Brazilian club
 *  league_summary         goals averages, home/away win rates
 *  biggest_wins           most lopsided results
 *  season_comparison      compare two seasons
 *  best_venue_record      best home/away records
 */

import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { z } from 'zod';
import { knownCanonicalTeams } from './aliasLookup.js';
import {
  formatBiggestWins,
  formatHeadToHead,
  formatLeagueSummary,
  formatMatchLine,
  formatMatchList,
  formatPlayer,
  formatPlayers,
  formatStandings,
  formatTeamStats,
} from './format.js';
import { foldText } from './normalize.js';
import {
  competitionsOfTeam,
  headToHead,
  lastMeeting,
  searchMatches,
} from './queries/matches.js';
import {
  competitionOverview,
  getStandings,
  participantsChange,
  seasonsOfCompetition,
} from './queries/competitions.js';
import { braziliansAtBrazilianClubs, findPlayer, searchPlayers } from './queries/players.js';
import { teamStats, teamRanking } from './queries/teams.js';
import {
  bestVenueRecord,
  biggestWins,
  compareSeasons,
  leagueSummary,
  recentForm,
} from './queries/stats.js';
import type { DataStore } from './store.js';
import type { CompetitionId, MatchFilters } from './types.js';
import { competitionLabel, COMPETITION_LABELS } from './types.js';

/** Map friendly competition names/ids to canonical ids. */
export function resolveCompetition(input: string): CompetitionId | null {
  const t = foldText(input);
  const squeeze = t.replace(/[^a-z0-9]/g, '');
  const table: Array<[CompetitionId, string[]]> = [
    ['brasileirao', ['brasileirao', 'seriea', 'campeonatobrasileiro', 'brasileiraoseriesa', 'leaguea', 'a']],
    ['copa_do_brasil', ['copadobrasil', 'copadobrasil', 'copadosbrasil', 'cup', 'cb']],
    ['copa_libertadores', ['libertadores', 'copalibertadores', 'copoliberaldoadores', 'libertador']],
    ['serie_b', ['serieb', 'b']],
    ['serie_c', ['seriec', 'c']],
  ];
  for (const [id, names] of table) {
    if (names.includes(squeeze) || names.includes(t)) return id;
  }
  // substring fallback
  if (t.includes('libertadores')) return 'copa_libertadores';
  if (t.includes('copa do brasil') || squeeze.includes('copadobrasil')) return 'copa_do_brasil';
  if (t.includes('serie b') || squeeze === 'serieb') return 'serie_b';
  if (t.includes('serie c') || squeeze === 'seriec') return 'serie_c';
  if (t.includes('brasileirao') || t.includes('serie a') || t.includes('campeonato brasileiro')) {
    return 'brasileirao';
  }
  return null;
}

const COMPETITION_OPTIONS = Object.values(COMPETITION_LABELS);

function text(value: string) {
  return { content: [{ type: 'text' as const, text: value }] };
}

function errorText(message: string) {
  return { content: [{ type: 'text' as const, text: `Error: ${message}` }], isError: true };
}

/** Wrap a handler so unexpected failures become MCP tool errors, not crashes. */
function guard(fn: () => { content: Array<{ type: 'text'; text: string }>; isError?: boolean }) {
  try {
    return fn();
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    return errorText(message);
  }
}

/** Create the MCP server with all tools and resources registered. */
export function createServer(store: DataStore): McpServer {
  const server = new McpServer({
    name: 'brazilian-soccer',
    version: '1.0.0',
  });

  const readAnnotations = { title: 'Brazilian soccer query', readOnlyHint: true };

  // ---------------------------------------------------------------- datasets
  server.registerTool(
    'list_datasets',
    {
      description:
        'List the CSV datasets backing this server: files, row counts, seasons, competitions, licenses and source URLs. Call this first to discover what data is available.',
      inputSchema: {},
      annotations: readAnnotations,
    },
    () =>
      guard(() => {
        const lines = store.datasets.map((d) => {
          const seasons = d.seasons.length > 0 ? `${d.seasons[0]}-${d.seasons[d.seasons.length - 1]}` : 'n/a';
          return [
            `${d.file} — ${d.rows} rows`,
            `  description: ${d.description}`,
            `  competitions: ${d.competitions.map((c) => COMPETITION_LABELS[c as CompetitionId] ?? c).join(', ')}`,
            `  seasons: ${seasons}`,
            `  license: ${d.license}`,
            `  source: ${d.source}`,
          ].join('\n');
        });
        const totals = `Brazilian soccer knowledge graph: ${store.matches.length} match records across ${store.datasets.filter((d) => d.file.endsWith('.csv') && d.file !== 'fifa_data.csv').length} match files, ${store.players.length} players.`;
        return text([totals, '', ...lines].join('\n'));
      }),
  );

  // ----------------------------------------------------------------- matches
  server.registerTool(
    'search_matches',
    {
      description:
        'Find matches across all datasets (Brasileirão, Copa do Brasil, Libertadores, Série B/C). Filter by team (any name variant, e.g. "Palmeiras-SP" or "Palmeiras"), opponent, competition, season, date range, cup round or stage. Team names are normalized: "Vasco" matches "Vasco da Gama-RJ", "Atlético Mineiro" matches "Atletico-MG".',
      inputSchema: {
        team: z.string().optional().describe('Team name to match (home or away), any spelling variant'),
        opponent: z.string().optional().describe('Opposing team name to match'),
        competition: z.string().optional().describe(`Competition filter: ${COMPETITION_OPTIONS.join(' | ')}`),
        season: z.string().optional().describe('Season year, e.g. "2019"'),
        date_from: z.string().optional().describe('Inclusive start date YYYY-MM-DD'),
        date_to: z.string().optional().describe('Inclusive end date YYYY-MM-DD'),
        source: z.string().optional().describe('Limit to one source CSV file name'),
        round: z.string().optional().describe('Cup round / matchday, e.g. "8" for Copa do Brasil final'),
        stage: z.string().optional().describe('Tournament stage, e.g. "final", "semifinals", "group stage"'),
        limit: z.number().int().positive().max(500).optional().describe('Maximum results (default 50)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const filters: MatchFilters = {
          team: args.team,
          opponent: args.opponent,
          season: args.season,
          dateFrom: args.date_from,
          dateTo: args.date_to,
          source: args.source,
          round: args.round,
          stage: args.stage,
          limit: args.limit,
        };
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}". Known: ${COMPETITION_OPTIONS.join(', ')}`);
          filters.competition = comp;
        }
        const matches = searchMatches(store, filters);
        const parts: string[] = [];
        const criteria: string[] = [];
        if (filters.team) criteria.push(`team=${filters.team}`);
        if (filters.opponent) criteria.push(`opponent=${filters.opponent}`);
        if (filters.competition) criteria.push(`competition=${competitionLabel(filters.competition)}`);
        if (filters.season) criteria.push(`season=${filters.season}`);
        if (filters.dateFrom || filters.dateTo) criteria.push(`dates ${filters.dateFrom ?? '…'}..${filters.dateTo ?? '…'}`);
        const title =
          matches.length === 0
            ? 'No matches found'
            : `Found ${matches.length} match${matches.length === 1 ? '' : 'es'}${criteria.length ? ` (${criteria.join(', ')})` : ''}`;
        parts.push(formatMatchList(matches, title));
        if (filters.team && filters.opponent && matches.length > 0) {
          const h2h = headToHead(store, filters.team, filters.opponent, {
            competition: filters.competition,
            season: filters.season,
          });
          parts.push('');
          parts.push(
            `Head-to-head in dataset: ${h2h.teamA} ${h2h.teamAWins} wins, ${h2h.teamB} ${h2h.teamBWins} wins, ${h2h.draws} draws`,
          );
        }
        return text(parts.join('\n'));
      }),
  );

  server.registerTool(
    'head_to_head',
    {
      description:
        'Compare two clubs head-to-head: all matches between them across every dataset, plus win/draw/loss summary and goals. Example: "Compare Palmeiras and Santos".',
      inputSchema: {
        team_a: z.string().describe('First club, any name variant'),
        team_b: z.string().describe('Second club, any name variant'),
        competition: z.string().optional().describe('Optional competition filter'),
        season: z.string().optional().describe('Optional season filter'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const h2h = headToHead(store, args.team_a, args.team_b, { competition, season: args.season });
        return text(formatHeadToHead(h2h));
      }),
  );

  server.registerTool(
    'last_meeting',
    {
      description:
        'When did two clubs last play each other, and what was the score? Example: "When did Flamengo last play Corinthians?"',
      inputSchema: {
        team_a: z.string().describe('First club'),
        team_b: z.string().describe('Second club'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const match = lastMeeting(store, args.team_a, args.team_b);
        if (!match) return text(`No matches found between ${args.team_a} and ${args.team_b} in the dataset.`);
        return text(`Most recent meeting:\n- ${formatMatchLine(match, { withCompetition: true })}`);
      }),
  );

  // ------------------------------------------------------------------- teams
  server.registerTool(
    'team_stats',
    {
      description:
        'Team record: matches, wins/draws/losses, goals for/against, points, win rate — optionally filtered by venue (home/away), competition and season. Example: "What is Corinthians home record in 2022?".',
      inputSchema: {
        team: z.string().describe('Club name, any variant'),
        venue: z.enum(['home', 'away']).optional().describe('Restrict to home or away matches'),
        competition: z.string().optional().describe('Competition filter'),
        season: z.string().optional().describe('Season year filter'),
        source: z.string().optional().describe('Force a specific source CSV'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const stats = teamStats(store, {
          team: args.team,
          competition,
          season: args.season,
          venue: args.venue,
          source: args.source,
        });
        if (stats.record.matches === 0) {
          return text(`No matches found for "${args.team}" with the given filters.`);
        }
        return text(formatTeamStats(stats, { venue: args.venue, competition, season: args.season }));
      }),
  );

  server.registerTool(
    'team_ranking',
    {
      description:
        'Rank teams within a competition (and season) by points, goals scored, goal difference or wins. Example: "Which team scored the most goals in Serie A 2023?".',
      inputSchema: {
        competition: z.string().describe('Competition, e.g. "Brasileirão (Série A)"'),
        season: z.string().optional().describe('Season year, e.g. "2023"'),
        metric: z.enum(['points', 'goalsFor', 'goalDiff', 'wins']).optional().describe('Ranking metric (default points)'),
        source: z.string().optional().describe('Force a specific source CSV'),
        limit: z.number().int().positive().max(100).optional().describe('Rows to return (default 10)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const comp = resolveCompetition(args.competition);
        if (!comp) return errorText(`Unknown competition "${args.competition}". Known: ${COMPETITION_OPTIONS.join(', ')}`);
        const rows = teamRanking(store, {
          competition: comp,
          season: args.season,
          metric: args.metric ?? 'points',
          source: args.source,
          limit: args.limit ?? 10,
        });
        if (rows.length === 0) return text(`No data for ${args.competition}${args.season ? ` ${args.season}` : ''}.`);
        const metric = args.metric ?? 'points';
        const lines = [`${COMPETITION_LABELS[comp]}${args.season ? ` ${args.season}` : ''} — top ${rows.length} by ${metric}:`];
        rows.forEach((r, i) => {
          const value =
            metric === 'goalsFor' ? `${r.goalsFor} goals` :
            metric === 'goalDiff' ? `${r.goalDiff >= 0 ? '+' : ''}${r.goalDiff} GD` :
            metric === 'wins' ? `${r.wins} wins` :
            `${r.points} pts`;
          lines.push(`${i + 1}. ${r.team} — ${value} (${r.wins}W ${r.draws}D ${r.losses}L, GF ${r.goalsFor} GA ${r.goalsAgainst})`);
        });
        return text(lines.join('\n'));
      }),
  );

  server.registerTool(
    'team_competitions',
    {
      description:
        'Which competitions has a club played in, across all datasets? Example: "What competitions has Palmeiras played in?"',
      inputSchema: {
        team: z.string().describe('Club name, any variant'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const comps = competitionsOfTeam(store, args.team);
        if (comps.length === 0) return text(`No matches found for "${args.team}" in any dataset.`);
        return text(`Competitions featuring ${args.team}:\n` + comps.map((c) => `- ${c}`).join('\n'));
      }),
  );

  server.registerTool(
    'team_form',
    {
      description:
        "A team's most recent results as a form string (e.g. W-D-W-L-W), oldest to newest, with the underlying matches.",
      inputSchema: {
        team: z.string().describe('Club name, any variant'),
        count: z.number().int().positive().max(20).optional().describe('How many recent matches (default 5)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const { form, matches } = recentForm(store, args.team, args.count ?? 5);
        if (matches.length === 0) return text(`No matches found for "${args.team}".`);
        const lines = [`${args.team} recent form (oldest→newest): ${form}`, ''];
        for (const m of matches) lines.push(`- ${formatMatchLine(m)}`);
        return text(lines.join('\n'));
      }),
  );

  // ------------------------------------------------------------ competitions
  server.registerTool(
    'get_standings',
    {
      description:
        'Computed league table for a competition and season, derived from match results (3 pts win, 1 pt draw; ties broken by goal difference then goals scored). Example: "Who won the 2019 Brasileirão?".',
      inputSchema: {
        competition: z.string().describe(`Competition: ${COMPETITION_OPTIONS.join(' | ')}`),
        season: z.string().describe('Season year, e.g. "2019"'),
        source: z.string().optional().describe('Force a specific source CSV instead of the best available'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const comp = resolveCompetition(args.competition);
        if (!comp) return errorText(`Unknown competition "${args.competition}". Known: ${COMPETITION_OPTIONS.join(', ')}`);
        const table = getStandings(store, comp, args.season, args.source);
        if (!table) {
          const seasons = seasonsOfCompetition(store, comp);
          return text(
            `No standings data for ${COMPETITION_LABELS[comp]} season ${args.season}.` +
              (seasons.length ? ` Available seasons: ${seasons.join(', ')}` : ''),
          );
        }
        return text(formatStandings(table));
      }),
  );

  server.registerTool(
    'season_change',
    {
      description:
        'Which teams left and which arrived in a competition between two consecutive seasons (computed from standings). Answers "Which teams were relegated in 2020?" — i.e. use from_season=2019, to_season=2020 for relegation after 2019.',
      inputSchema: {
        competition: z.string().describe(`Competition: ${COMPETITION_OPTIONS.join(' | ')}`),
        from_season: z.string().describe('Earlier season year, e.g. "2019"'),
        to_season: z.string().describe('Later season year, e.g. "2020"'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const comp = resolveCompetition(args.competition);
        if (!comp) return errorText(`Unknown competition "${args.competition}". Known: ${COMPETITION_OPTIONS.join(', ')}`);
        const change = participantsChange(store, comp, args.from_season, args.to_season);
        if (!change) {
          return text(
            `No standings data for ${COMPETITION_LABELS[comp]} seasons ${args.from_season} and/or ${args.to_season}.`,
          );
        }
        const lines = [
          `${COMPETITION_LABELS[comp]}: ${args.from_season} → ${args.to_season}`,
          `(sources: ${change.fromSource}, ${change.toSource})`,
          '',
          `Relegated / departed (${change.departed.length}):`,
          ...(change.departed.length ? change.departed.map((t) => `- ${t}`) : ['- none']),
          '',
          `Promoted / arrived (${change.arrived.length}):`,
          ...(change.arrived.length ? change.arrived.map((t) => `- ${t}`) : ['- none']),
        ];
        return text(lines.join('\n'));
      }),
  );

  // ----------------------------------------------------------------- players
  server.registerTool(
    'search_players',
    {
      description:
        'Search the FIFA player database (~18k players): by name (accent-insensitive), nationality ("Brazil"), club ("Santos" — never matches "Santos Laguna"), position code or group (GK/DF/MF/FW), minimum overall rating. Sorted by overall by default.',
      inputSchema: {
        name: z.string().optional().describe('Player name or name fragment, e.g. "Neymar"'),
        nationality: z.string().optional().describe('Nationality, e.g. "Brazil"'),
        club: z.string().optional().describe('Club name, e.g. "Fluminense", "Atlético Mineiro"'),
        position: z.string().optional().describe('Exact FIFA position code, e.g. "ST", "LW", "GK"'),
        position_group: z.enum(['GK', 'DF', 'MF', 'FW']).optional().describe('Position group filter'),
        min_overall: z.number().int().min(0).max(99).optional().describe('Minimum overall rating'),
        sort: z.enum(['overall', 'potential', 'name', 'age']).optional().describe('Sort order (default overall)'),
        limit: z.number().int().positive().max(200).optional().describe('Maximum results (default 25)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const players = searchPlayers(store, {
          name: args.name,
          nationality: args.nationality,
          club: args.club,
          position: args.position,
          positionGroup: args.position_group,
          minOverall: args.min_overall,
          sort: args.sort,
          limit: args.limit,
        });
        const criteria: string[] = [];
        if (args.name) criteria.push(`name~"${args.name}"`);
        if (args.nationality) criteria.push(`nationality=${args.nationality}`);
        if (args.club) criteria.push(`club="${args.club}"`);
        if (args.position) criteria.push(`position=${args.position}`);
        if (args.position_group) criteria.push(`group=${args.position_group}`);
        if (args.min_overall !== undefined) criteria.push(`overall>=${args.min_overall}`);
        const title =
          players.length === 0
            ? 'No players found'
            : `Found ${players.length} player${players.length === 1 ? '' : 's'}${criteria.length ? ` (${criteria.join(', ')})` : ''}`;
        return text(formatPlayers(players, title));
      }),
  );

  server.registerTool(
    'get_player',
    {
      description:
        'Look up one player by name and return a full card (ratings, club, position, physical attributes, value). Example: "Who is Gabriel Barbosa?".',
      inputSchema: {
        name: z.string().describe('Player name, e.g. "Gabriel Barbosa"'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const player = findPlayer(store, args.name);
        if (!player) return text(`No player named "${args.name}" found in the FIFA database.`);
        return text(formatPlayer(player));
      }),
  );

  server.registerTool(
    'brazilians_at_clubs',
    {
      description:
        'Brazilian nationalities grouped by Brazilian club present in the FIFA database, with player counts and average ratings. Example: "Brazilian players at Brazilian clubs".',
      inputSchema: {
        min_overall: z.number().int().min(0).max(99).optional().describe('Only count players with overall >= this'),
        limit: z.number().int().positive().max(100).optional().describe('Maximum clubs to list'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        const rows = braziliansAtBrazilianClubs(store, {
          minOverall: args.min_overall,
          limit: args.limit ?? 20,
        });
        if (rows.length === 0) return text('No Brazilian players at Brazilian clubs matched the filters.');
        const lines = ['Brazilian players at Brazilian clubs (FIFA database):'];
        rows.forEach((r) => {
          lines.push(`- ${r.club}: ${r.players} players (avg rating: ${r.avgOverall}), top: ${r.topPlayer}`);
        });
        return text(lines.join('\n'));
      }),
  );

  // ------------------------------------------------------------------- stats
  server.registerTool(
    'league_summary',
    {
      description:
        'Aggregates for a competition (and season): matches, average goals per match, home/away win rates and average goals. Example: "What is the average goals per match in the Brasileirão?".',
      inputSchema: {
        competition: z.string().optional().describe('Competition filter (omit for the best available dataset overall)'),
        season: z.string().optional().describe('Season year filter'),
        source: z.string().optional().describe('Force a specific source CSV'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const summary = leagueSummary(store, { competition, season: args.season, source: args.source });
        if (!summary) return text('No matches matched the given filters.');
        return text(formatLeagueSummary(summary));
      }),
  );

  server.registerTool(
    'biggest_wins',
    {
      description:
        'The most lopsided victories in the dataset(s), by goal margin. Example: "Show me the biggest wins in the dataset".',
      inputSchema: {
        competition: z.string().optional().describe('Competition filter'),
        season: z.string().optional().describe('Season year filter'),
        source: z.string().optional().describe('Force a specific source CSV'),
        limit: z.number().int().positive().max(50).optional().describe('How many results (default 10)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const matches = biggestWins(store, { competition, season: args.season, source: args.source, limit: args.limit ?? 10 });
        const scope = [competition ? competitionLabel(competition) : 'all competitions', args.season].filter(Boolean).join(' ');
        return text(formatBiggestWins(matches, `Biggest victories (${scope}):`));
      }),
  );

  server.registerTool(
    'season_comparison',
    {
      description:
        'Compare two seasons of a competition: matches, average goals, home/away win rates side by side. Example: "Compare the 2018 and 2019 seasons".',
      inputSchema: {
        season_a: z.string().describe('First season year, e.g. "2018"'),
        season_b: z.string().describe('Second season year, e.g. "2019"'),
        competition: z.string().optional().describe('Competition filter (default: all)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const cmp = compareSeasons(store, args.season_a, args.season_b, competition);
        const lines = [`Season comparison (${cmp.competition === 'all' ? 'all competitions' : COMPETITION_LABELS[cmp.competition as CompetitionId]}):`, ''];
        for (const s of [cmp.seasonA, cmp.seasonB]) {
          if (!s) {
            lines.push('No data for one of the requested seasons.');
            continue;
          }
          lines.push(formatLeagueSummary(s));
          lines.push('');
        }
        return text(lines.join('\n'));
      }),
  );

  server.registerTool(
    'best_venue_record',
    {
      description:
        'Teams with the best record at a venue (home or away) within a competition/season, ranked by win rate. Example: "Which team has the best away record?".',
      inputSchema: {
        venue: z.enum(['home', 'away']).describe('Venue to rank by'),
        competition: z.string().optional().describe('Competition filter'),
        season: z.string().optional().describe('Season year filter'),
        source: z.string().optional().describe('Force a specific source CSV'),
        limit: z.number().int().positive().max(50).optional().describe('Rows to return (default 10)'),
      },
      annotations: readAnnotations,
    },
    (args) =>
      guard(() => {
        let competition: string | undefined;
        if (args.competition) {
          const comp = resolveCompetition(args.competition);
          if (!comp) return errorText(`Unknown competition "${args.competition}".`);
          competition = comp;
        }
        const rows = bestVenueRecord(store, {
          venue: args.venue,
          competition,
          season: args.season,
          source: args.source,
          limit: args.limit ?? 10,
        });
        if (rows.length === 0) return text('No data for the given filters.');
        const lines = [`Best ${args.venue} records${competition ? ` (${competitionLabel(competition)})` : ''}${args.season ? ` ${args.season}` : ''}:`];
        rows.forEach((r, i) => {
          lines.push(`${i + 1}. ${r.team} — ${r.winRate}% win rate (${r.wins}W in ${r.matches}), GF ${r.goalsFor} GA ${r.goalsAgainst}`);
        });
        return text(lines.join('\n'));
      }),
  );

  // --------------------------------------------------------------- resources
  server.registerResource(
    'dataset-catalog',
    'brazilian-soccer://datasets',
    {
      description: 'Catalog of the CSV datasets loaded by this server, with row counts and licenses.',
      mimeType: 'text/plain',
    },
    async (uri) => ({
      contents: [
        {
          uri: uri.href,
          mimeType: 'text/plain',
          text: store.datasets
            .map(
              (d) =>
                `${d.file}: ${d.rows} rows | ${d.description} | license ${d.license}\nsource: ${d.source}\ncolumns: ${d.columns.join(', ')}`,
            )
            .join('\n\n'),
        },
      ],
    }),
  );

  server.registerResource(
    'competition-overview',
    'brazilian-soccer://competitions',
    {
      description: 'Competitions in the data with their seasons, match counts and sources.',
      mimeType: 'text/plain',
    },
    async (uri) => ({
      contents: [
        {
          uri: uri.href,
          mimeType: 'text/plain',
          text: competitionOverview(store)
            .map(
              (c) =>
                `${COMPETITION_LABELS[c.competition as CompetitionId] ?? c.competition}: ${c.matches} matches, seasons ${c.seasons.join(', ')} (sources: ${c.sources.join(', ')})`,
            )
            .join('\n'),
        },
      ],
    }),
  );

  server.registerResource(
    'team-registry',
    'brazilian-soccer://teams',
    {
      description: 'Canonical club names known to the team-name registry.',
      mimeType: 'text/plain',
    },
    async (uri) => ({
      contents: [
        {
          uri: uri.href,
          mimeType: 'text/plain',
          text: knownCanonicalTeams().join('\n'),
        },
      ],
    }),
  );

  return server;
}
