/**
 * Response formatting: turns query results into the plain-text shapes shown in
 * the specification's "Example answer format" sections.
 */

import type { DataStore } from './datastore.js';
import { teamDisplayName, type BiggestWin, type ClubPlayerSummaryRow, type LeagueStats, type MatchSearchResult, type PlayerSearchResult, type StandingsResult, type TeamStatsResult } from './queries.js';
import type { CompetitionId, MatchRecord, PlayerRecord, RecordSummary, StandingRow } from './types.js';

/** "2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Série A, Round 22)" */
export function formatMatchLine(store: DataStore, m: MatchRecord, opts: { showCompetition?: boolean } = {}): string {
  const home = teamDisplayName(store, m.homeTeamKey);
  const away = teamDisplayName(store, m.awayTeamKey);
  const score = m.homeGoals !== null && m.awayGoals !== null ? `${m.homeGoals}-${m.awayGoals}` : 'vs (score unknown)';
  const date = m.date ?? 'date unknown';
  const extras: string[] = [];
  if (opts.showCompetition !== false) extras.push(m.competition);
  if (m.round) extras.push(`Round ${m.round}`);
  if (m.stage) extras.push(m.stage);
  if (m.season !== null && opts.showCompetition === false) extras.push(String(m.season));
  const suffix = extras.length > 0 ? ` (${extras.join(', ')})` : '';
  return `${date}: ${home} ${score} ${away}${suffix}`;
}

export function formatMatchList(store: DataStore, result: MatchSearchResult, opts: { showCompetition?: boolean; max?: number } = {}): string {
  const max = opts.max ?? result.returned;
  const lines = result.matches.slice(0, max).map((m) => formatMatchLine(store, m, opts));
  if (result.totalMatched > lines.length) {
    lines.push(`... (${result.totalMatched - lines.length} more matches in dataset)`);
  }
  if (lines.length === 0) return 'No matches found.';
  return lines.join('\n');
}

function formatRecord(r: RecordSummary): string {
  const pct = (r.winRate * 100).toFixed(1);
  return [
    `- Matches: ${r.played}`,
    `- Wins: ${r.wins}, Draws: ${r.draws}, Losses: ${r.losses}`,
    `- Goals For: ${r.goalsFor}, Goals Against: ${r.goalsAgainst} (GD ${r.goalDiff >= 0 ? '+' : ''}${r.goalDiff})`,
    `- Points: ${r.points}`,
    `- Win rate: ${pct}%`,
  ].join('\n');
}

export function formatTeamStats(stats: TeamStatsResult): string {
  const out: string[] = [];
  out.push(`${stats.team} — ${stats.scope}:`);
  out.push(formatRecord(stats.record));
  if (stats.scope.includes('home') || stats.scope.includes('away')) {
    // venue-scoped queries already filter; skip splits
  } else {
    out.push(`Home: ${stats.home.wins}W ${stats.home.draws}D ${stats.home.losses}L, GF ${stats.home.goalsFor} / GA ${stats.home.goalsAgainst} (${stats.home.played} matches)`);
    out.push(`Away: ${stats.away.wins}W ${stats.away.draws}D ${stats.away.losses}L, GF ${stats.away.goalsFor} / GA ${stats.away.goalsAgainst} (${stats.away.played} matches)`);
  }
  if (stats.byCompetition.length > 1) {
    out.push('By competition:');
    for (const c of stats.byCompetition) {
      out.push(`  - ${c.competition}: ${c.record.played} matches, ${c.record.wins}W ${c.record.draws}D ${c.record.losses}L, GF ${c.record.goalsFor} / GA ${c.record.goalsAgainst}`);
    }
  }
  if (stats.form.length > 0) {
    out.push(`Recent form: ${stats.form.map((f) => `${f.result} (${f.date ?? '?'}, ${f.opponent} ${f.score})`).join(', ')}`);
  }
  if (stats.matchesWithUnknownScore > 0) {
    out.push(`Note: ${stats.matchesWithUnknownScore} match(es) excluded (score unknown in source data).`);
  }
  return out.join('\n');
}

function formatStandingRow(row: StandingRow, rank: number): string {
  return `${rank}. ${row.team} - ${row.points} pts (${row.wins}W, ${row.draws}D, ${row.losses}L) - GF ${row.goalsFor}, GA ${row.goalsAgainst}, GD ${row.goalDiff >= 0 ? '+' : ''}${row.goalDiff} - ${row.played} played`;
}

export function formatStandings(result: StandingsResult): string {
  const out: string[] = [];
  out.push(`${result.season} ${result.competition} — final standings (calculated from matches):`);
  result.table.forEach((row, i) => {
    let line = formatStandingRow(row, i + 1);
    if (i === 0 && result.champion) line += ' - Champion';
    if (result.relegationZone?.includes(row.team)) line += ' - relegation zone (computed)';
    out.push(line);
  });
  if (result.excludedMatches > 0) {
    out.push(`Note: ${result.excludedMatches} match(es) excluded (score unknown in source data).`);
  }
  return out.join('\n');
}

export function formatPlayerLine(p: PlayerRecord, rank?: number): string {
  const prefix = rank !== undefined ? `${rank}. ` : '- ';
  const overall = p.overall !== null ? `Overall: ${p.overall}` : 'Overall: n/a';
  const potential = p.potential !== null ? `, Potential: ${p.potential}` : '';
  const pos = p.position ? `, Position: ${p.position}` : '';
  const club = p.club ? `, Club: ${p.club}` : ', Club: free agent';
  const age = p.age !== null ? `, Age: ${p.age}` : '';
  const nat = p.nationality ? ` (${p.nationality})` : '';
  return `${prefix}${p.name}${nat} - ${overall}${potential}${pos}${club}${age}`;
}

export function formatPlayerSearch(result: PlayerSearchResult): string {
  if (result.players.length === 0) return 'No players found.';
  const lines = result.players.map((p, i) => formatPlayerLine(p, i + 1));
  if (result.note) lines.push(result.note);
  return lines.join('\n');
}

export function formatClubSummary(rows: ClubPlayerSummaryRow[]): string {
  if (rows.length === 0) return 'No clubs found.';
  const lines = rows.map((r) => {
    const tops = r.topPlayers.map((p) => `${p.name} (${p.overall}, ${p.position})`).join(', ');
    return `- ${r.club}: ${r.players} players (avg rating: ${r.avgOverall}, best: ${r.maxOverall})${tops ? ` — top: ${tops}` : ''}`;
  });
  return lines.join('\n');
}

export function formatLeagueStats(stats: LeagueStats): string {
  const out: string[] = [];
  out.push(`${stats.competition} — ${stats.scope}:`);
  out.push(`- Matches: ${stats.matches} (${stats.matchesWithScore} with known score)`);
  out.push(`- Total goals: ${stats.totalGoals}`);
  out.push(`- Average goals per match: ${stats.avgGoalsPerMatch.toFixed(2)}`);
  out.push(`- Home wins: ${stats.homeWins} (${(stats.homeWinRate * 100).toFixed(1)}%)`);
  out.push(`- Draws: ${stats.draws} (${(stats.drawRate * 100).toFixed(1)}%)`);
  out.push(`- Away wins: ${stats.awayWins} (${(stats.awayWinRate * 100).toFixed(1)}%)`);
  if (stats.highestScoringMatch) {
    out.push(`- Highest scoring match: ${stats.highestScoringMatch.date ?? 'date unknown'}: ${stats.highestScoringMatch.line} (${stats.highestScoringMatch.goals} goals)`);
  }
  return out.join('\n');
}

export function formatBiggestWins(wins: BiggestWin[]): string {
  if (wins.length === 0) return 'No matches found.';
  return wins
    .map((w, i) => `${i + 1}. ${w.date ?? 'date unknown'}: ${w.line} (margin ${w.margin}) — ${w.competition}${w.season !== null ? ` ${w.season}` : ''}`)
    .join('\n');
}

export function formatHeadToHead(
  store: DataStore,
  h2h: {
    teamA: string; teamB: string; totalMatches: number;
    aWins: number; bWins: number; draws: number; goalsA: number; goalsB: number;
    matches: MatchRecord[];
  },
  max = 20,
): string {
  const out: string[] = [];
  out.push(`${h2h.teamA} vs ${h2h.teamB} — head-to-head in dataset:`);
  out.push(`- Matches: ${h2h.totalMatches}`);
  out.push(`- ${h2h.teamA} wins: ${h2h.aWins}, ${h2h.teamB} wins: ${h2h.bWins}, draws: ${h2h.draws}`);
  out.push(`- Goals: ${h2h.teamA} ${h2h.goalsA}, ${h2h.teamB} ${h2h.goalsB}`);
  if (h2h.matches.length > 0) {
    out.push('Most recent meetings:');
    for (const m of h2h.matches.slice(0, max)) {
      out.push(`  ${formatMatchLine(store, m)}`);
    }
    if (h2h.totalMatches > max) out.push(`  ... (${h2h.totalMatches - max} more matches in dataset)`);
  }
  return out.join('\n');
}

export function formatRankings(result: { metric: string; season: number; competition: string; rows: Array<{ rank: number; team: string; value: number; played: number }> }): string {
  const out: string[] = [];
  out.push(`${result.competition} ${result.season} — teams ranked by ${result.metric}:`);
  for (const r of result.rows) {
    out.push(`${r.rank}. ${r.team} - ${r.value} (${r.played} played)`);
  }
  return out.join('\n');
}

export function formatCompetitionsForTeam(result: { team: string; competitions: Array<{ competition: string; matches: number; seasons: string; dateRange: string }> }): string {
  const out: string[] = [];
  out.push(`Competitions ${result.team} has played in (dataset):`);
  for (const c of result.competitions) {
    out.push(`- ${c.competition}: ${c.matches} matches, seasons ${c.seasons}, ${c.dateRange}`);
  }
  return out.join('\n');
}

export function formatDatasetInfo(info: import('./types.js').DatasetInfo): string {
  const out: string[] = [];
  out.push('Brazilian Soccer dataset overview:');
  for (const f of info.files) {
    out.push(`- ${f.file} [${f.competition}]: ${f.rows} rows, seasons ${f.seasonRange}, dates ${f.dateRange}`);
  }
  out.push(`Totals: ${info.totals.matches} unique matches, ${info.totals.uniqueTeams} teams, ${info.totals.players} players, ${info.totals.competitions} competitions.`);
  for (const n of info.notes) out.push(`Note: ${n}`);
  return out.join('\n');
}

/** Resolve a competition id from loose user input ("brasileirao", "serie a", ...). */
export function resolveCompetition(input: string | undefined): CompetitionId | undefined {
  if (!input) return undefined;
  const s = input.toLowerCase();
  if (s.includes('libertadores') || s.includes('libertadores')) return 'copa-libertadores';
  if (s.includes('copa do brasil') || s.includes('brazilian cup') || s.includes('copa do brazil')) return 'copa-do-brasil';
  if (s.includes('serie b') || s.includes('serie b')) return 'brasileirao-serie-b';
  if (s.includes('serie c')) return 'brasileirao-serie-c';
  if (s.includes('serie a') || s.includes('brasileirao') || s.includes('brasileirão') || s.includes('campeonato brasileiro')) return 'brasileirao-serie-a';
  return undefined;
}