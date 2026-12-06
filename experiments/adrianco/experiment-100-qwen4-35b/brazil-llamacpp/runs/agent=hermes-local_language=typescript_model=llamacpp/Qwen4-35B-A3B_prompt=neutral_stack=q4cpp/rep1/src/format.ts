/**
 * Human-readable response formatting.
 *
 * The specification shows example answer formats (match lists, team records,
 * standings tables, player lists). These functions render query results in
 * that plain-text style so an LLM can relay them directly.
 */

import type {
  HeadToHeadResult,
  Match,
  Player,
} from './types.js';
import { COMPETITION_LABELS } from './types.js';
import type { StandingsResult } from './queries/competitions.js';
import type { TeamStatsResult } from './queries/teams.js';
import type { LeagueSummary } from './queries/stats.js';

/** "2019-04-27: Flamengo 3-1 Cruzeiro (Brasileirão, round 2)" */
export function formatMatchLine(m: Match, opts: { withCompetition?: boolean } = {}): string {
  const date = m.date ?? m.season ?? 'date unknown';
  const score = `${m.home.name} ${m.homeGoals}-${m.awayGoals} ${m.away.name}`;
  const extras: string[] = [];
  if (opts.withCompetition !== false) {
    extras.push(COMPETITION_LABELS[m.competition]);
    if (m.round) extras.push(`round ${m.round}`);
    if (m.stage) extras.push(m.stage);
    if (m.season && !m.date) extras.push(`season ${m.season}`);
  }
  const suffix = extras.length > 0 ? ` (${extras.join(', ')})` : '';
  return `${date}: ${score}${suffix}`;
}

/** Full head-to-head report. */
export function formatHeadToHead(h2h: HeadToHeadResult, opts: { limit?: number } = {}): string {
  const limit = opts.limit ?? 20;
  const lines: string[] = [];
  lines.push(`${h2h.teamA} vs ${h2h.teamB} — head-to-head`);
  if (h2h.totalMatches === 0) {
    lines.push('No matches between these teams found in the dataset.');
    return lines.join('\n');
  }
  lines.push(
    `Head-to-head in dataset: ${h2h.teamA} ${h2h.teamAWins} wins, ${h2h.teamB} ${h2h.teamBWins} wins, ${h2h.draws} draws`,
  );
  lines.push(`Goals: ${h2h.teamA} ${h2h.teamAGoals} — ${h2h.teamB} ${h2h.teamBGoals}`);
  lines.push('');
  const shown = h2h.matches.slice(-limit);
  for (const m of shown) lines.push(`- ${formatMatchLine(m)}`);
  if (h2h.matches.length > shown.length) {
    lines.push(`... (${h2h.matches.length - shown.length} earlier matches in dataset)`);
  }
  return lines.join('\n');
}

/** Team record report in the spec's style. */
export function formatTeamStats(stats: TeamStatsResult, opts: { venue?: string; competition?: string; season?: string } = {}): string {
  const r = stats.record;
  const scope: string[] = [];
  if (opts.season) scope.push(opts.season);
  if (opts.competition) scope.push(COMPETITION_LABELS[opts.competition as keyof typeof COMPETITION_LABELS] ?? opts.competition);
  if (opts.venue) scope.push(`${opts.venue} venue`);
  const scopeStr = scope.length > 0 ? ` (${scope.join(', ')})` : ' (all competitions in dataset)';
  const lines: string[] = [];
  lines.push(`${stats.team}${scopeStr}:`);
  lines.push(`- Matches: ${r.matches}`);
  lines.push(`- Wins: ${r.wins}, Draws: ${r.draws}, Losses: ${r.losses}`);
  lines.push(`- Goals For: ${r.goalsFor}, Goals Against: ${r.goalsAgainst} (diff ${r.goalDiff >= 0 ? '+' : ''}${r.goalDiff})`);
  lines.push(`- Points: ${r.points}`);
  lines.push(`- Win rate: ${r.winRate}%`);
  if (stats.byCompetition.length > 1) {
    lines.push('');
    lines.push('By competition:');
    for (const row of stats.byCompetition) {
      lines.push(
        `- ${row.competition}: ${row.record.matches} matches, ${row.record.wins}W ${row.record.draws}D ${row.record.losses}L, ${row.record.goalsFor}:${row.record.goalsAgainst}`,
      );
    }
  }
  if (stats.sources.length > 0) {
    lines.push('');
    lines.push(`Sources: ${stats.sources.join(', ')}`);
  }
  return lines.join('\n');
}

/** League table in the spec's style. */
export function formatStandings(table: StandingsResult): string {
  const lines: string[] = [];
  const label = COMPETITION_LABELS[table.competition as keyof typeof COMPETITION_LABELS] ?? table.competition;
  lines.push(`${label} ${table.season} — computed standings (from ${table.source})`);
  if (!table.complete) {
    lines.push('Note: dataset appears incomplete for this season; tables may not reflect the official final standings.');
  }
  for (const row of table.rows) {
    const champion = row.rank === 1 ? ' - Champion' : '';
    lines.push(
      `${row.rank}. ${row.team} - ${row.points} pts (${row.wins}W, ${row.draws}D, ${row.losses}L) GF ${row.goalsFor} GA ${row.goalsAgainst}${champion}`,
    );
  }
  return lines.join('\n');
}

/** Player list. */
export function formatPlayers(players: Player[], title?: string): string {
  const lines: string[] = [];
  if (title) lines.push(title);
  if (players.length === 0) {
    lines.push('No players found.');
    return lines.join('\n');
  }
  players.forEach((p, i) => {
    const bits = [
      p.overall !== null ? `Overall: ${p.overall}` : null,
      p.potential !== null ? `Potential: ${p.potential}` : null,
      p.position ? `Position: ${p.position}` : null,
      p.club ? `Club: ${p.club}` : null,
      p.nationality ? `Nationality: ${p.nationality}` : null,
      p.age !== null ? `Age: ${p.age}` : null,
    ].filter((x): x is string => x !== null);
    lines.push(`${i + 1}. ${p.name} - ${bits.join(', ')}`);
  });
  return lines.join('\n');
}

/** Single player card. */
export function formatPlayer(p: Player): string {
  const lines: string[] = [`${p.name}`];
  const push = (label: string, value: string | number | null): void => {
    if (value === null || value === undefined || value === '') return;
    lines.push(`- ${label}: ${value}`);
  };
  push('ID', p.id);
  push('Age', p.age);
  push('Nationality', p.nationality);
  push('Overall', p.overall);
  push('Potential', p.potential);
  push('Club', p.club);
  push('Position', p.position);
  push('Jersey Number', p.jerseyNumber);
  push('Height', p.height);
  push('Weight', p.weight);
  push('Preferred Foot', p.preferredFoot);
  push('Value', p.value);
  push('Wage', p.wage);
  push('Skill Moves', p.skillMoves);
  push('Weak Foot', p.weakFoot);
  return lines.join('\n');
}

/** Match list with a header. */
export function formatMatchList(matches: Match[], title: string, limitNote = true): string {
  const lines: string[] = [title];
  if (matches.length === 0) {
    lines.push('No matches found for the given criteria.');
    return lines.join('\n');
  }
  const shown = matches.slice(0, 50);
  for (const m of shown) lines.push(`- ${formatMatchLine(m)}`);
  if (limitNote && matches.length > shown.length) {
    lines.push(`... (${matches.length - shown.length} more matches; refine the query or raise the limit)`);
  }
  return lines.join('\n');
}

/** League summary report. */
export function formatLeagueSummary(s: LeagueSummary): string {
  const label =
    COMPETITION_LABELS[s.competition as keyof typeof COMPETITION_LABELS] ?? s.competition;
  const lines: string[] = [];
  lines.push(`${label}${s.season ? ` ${s.season}` : ''} — summary (from ${s.source})`);
  lines.push(`- Matches: ${s.matches}`);
  lines.push(`- Average goals per match: ${s.avgGoalsPerMatch}`);
  lines.push(`- Home win rate: ${s.homeWinRate}% (${s.homeWins} home wins, ${s.awayWins} away wins, ${s.draws} draws)`);
  lines.push(`- Average goals: ${s.homeGoalsAvg} home / ${s.awayGoalsAvg} away per match`);
  return lines.join('\n');
}

/** Biggest wins list. */
export function formatBiggestWins(matches: Match[], title: string): string {
  const lines: string[] = [title];
  if (matches.length === 0) {
    lines.push('No matches found.');
    return lines.join('\n');
  }
  matches.forEach((m, i) => {
    lines.push(`${i + 1}. ${formatMatchLine(m)}`);
  });
  return lines.join('\n');
}
