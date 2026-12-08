/**
 * Response formatting: turns query results into readable plain-text blocks
 * in the style shown in the specification (match lists, league tables,
 * head-to-head summaries, player lists, ...).
 */

import type { DataStore } from './data.ts';
import type {
  BigWin,
  DatasetStatsResult,
  HeadToHeadResult,
  MatchSearchResult,
  PlayerSearchResult,
  PlayerStatsResult,
  RankingResult,
  RelegationResult,
  StandingsResult,
  TeamCompetitionsResult,
  TeamStatsResult,
} from './queries.ts';
import type { MatchRecord, PlayerRecord, RecordSummary, StandingRow } from './types.ts';

const pct = (n: number): string => `${n.toFixed(1)}%`;
const num = (n: number): string => (Number.isInteger(n) ? String(n) : n.toFixed(2));

/** One match rendered as a single line. */
export function formatMatchLine(m: MatchRecord): string {
  const date = m.date ?? 'date n/a';
  const hasScore = m.homeGoals !== null && m.awayGoals !== null;
  const score = hasScore ? `${m.homeGoals}-${m.awayGoals}` : 'vs';
  const bits: string[] = [m.competition];
  if (m.stage) bits.push(m.stage);
  if (m.round) bits.push(`Round ${m.round}`);
  const suffix = bits.length > 0 ? ` (${bits.join(', ')})` : '';
  const unavailable = hasScore ? '' : ' — result unavailable in source data';
  return `${date}: ${m.home.display} ${score} ${m.away.display}${suffix}${unavailable}`;
}

function matchList(matches: MatchRecord[], total: number): string {
  const lines = matches.map((m) => `- ${formatMatchLine(m)}`);
  if (total > matches.length) {
    lines.push(`- ... (${total - matches.length} more match(es) in dataset)`);
  }
  return lines.join('\n');
}

export function formatMatchSearch(res: MatchSearchResult): string {
  const header = `Match search — ${res.total} match(es) found [scope: ${res.scopeNote}]`;
  if (res.total === 0) {
    return `${header}\nNo matches found for the given filters.`;
  }
  return `${header}\n${matchList(res.matches, res.total)}`;
}

export function formatHeadToHead(res: HeadToHeadResult): string {
  const a = res.teamA.display || res.teamA.key;
  const b = res.teamB.display || res.teamB.key;
  if (res.total === 0) {
    return `Head-to-head: no matches found between "${a}" and "${b}" in the dataset.`;
  }
  const lines: string[] = [];
  lines.push(`${a} vs ${b} — ${res.total} match(es) in dataset:`);
  lines.push(matchList(res.matches, res.total));
  lines.push('');
  lines.push(
    `Head-to-head record: ${a} ${res.summary.aWins} wins, ${b} ${res.summary.bWins} wins, ${res.summary.draws} draws`,
  );
  if (res.summary.unavailable > 0) {
    lines.push(`(${res.summary.unavailable} match(es) without a recorded result are excluded from the record.)`);
  }
  if (res.lastMatch) {
    lines.push(`Most recent meeting: ${formatMatchLine(res.lastMatch)}`);
  }
  return lines.join('\n');
}

function formatRecordBlock(title: string, rec: RecordSummary): string[] {
  return [
    `${title}:`,
    `- Matches: ${rec.matches}`,
    `- Wins: ${rec.wins}, Draws: ${rec.draws}, Losses: ${rec.losses}`,
    `- Goals For: ${rec.goalsFor}, Goals Against: ${rec.goalsAgainst}`,
    `- Win rate: ${pct(rec.winRate)}`,
  ];
}

export function formatTeamStats(res: TeamStatsResult): string {
  const name = res.team.display || res.team.key;
  if (res.record.matches === 0 && res.record.unavailableResults === 0) {
    return `No matches found for "${name}" [scope: ${res.scopeNote}].`;
  }
  const lines: string[] = [];
  lines.push(`${name} — ${res.scopeNote}`);
  if (res.venue === 'all') {
    lines.push(...formatRecordBlock('Overall record', res.record));
    if (res.home.matches > 0) {
      lines.push(...formatRecordBlock('Home record', res.home));
    }
    if (res.away.matches > 0) {
      lines.push(...formatRecordBlock('Away record', res.away));
    }
  } else {
    const title = res.venue === 'home' ? 'Home record' : 'Away record';
    lines.push(...formatRecordBlock(title, res.record));
    const other = res.venue === 'home' ? res.away : res.home;
    if (other.matches > 0) {
      lines.push(
        `(For reference, the ${res.venue === 'home' ? 'away' : 'home'} record in the same scope: ` +
          `${other.matches} matches, ${other.wins}W ${other.draws}D ${other.losses}L, ` +
          `GF ${other.goalsFor} GA ${other.goalsAgainst}.)`,
      );
    }
  }
  if (res.bySeason.length > 1) {
    lines.push('By season:');
    for (const s of res.bySeason) {
      lines.push(
        `  ${s.season}: ${s.record.matches} matches, ${s.record.wins}W ${s.record.draws}D ${s.record.losses}L, GF ${s.record.goalsFor} GA ${s.record.goalsAgainst}`,
      );
    }
  }
  if (res.byCompetition.length > 1) {
    lines.push('By competition:');
    for (const c of res.byCompetition) {
      lines.push(
        `  ${c.label}: ${c.record.matches} matches, ${c.record.wins}W ${c.record.draws}D ${c.record.losses}L, GF ${c.record.goalsFor} GA ${c.record.goalsAgainst}`,
      );
    }
  }
  if (res.note) lines.push(`Note: ${res.note}`);
  return lines.join('\n');
}

export function formatTeamCompetitions(res: TeamCompetitionsResult): string {
  const name = res.team.display || res.team.key;
  if (res.competitions.length === 0) {
    return `No competitions found for "${name}" in the dataset.`;
  }
  const lines: string[] = [];
  lines.push(`Competitions played by ${name} (${res.totalMatches} matches total):`);
  for (const c of res.competitions) {
    const seasons = c.seasons.length > 0 ? `${c.seasons[0]}-${c.seasons[c.seasons.length - 1]}` : 'n/a';
    lines.push(
      `- ${c.label}: ${c.matches} matches (${c.wins}W ${c.draws}D ${c.losses}L, GF ${c.goalsFor} GA ${c.goalsAgainst}), seasons ${seasons}, source file(s): ${c.sources.join(', ')}`,
    );
  }
  return lines.join('\n');
}

function formatStandingRow(r: StandingRow, champion: boolean): string {
  const champ = champion ? ' - Champion' : '';
  return `${r.rank}. ${r.team} - ${r.points} pts (${r.wins}W, ${r.draws}D, ${r.losses}L) GF ${r.goalsFor} GA ${r.goalsAgainst}${champ}`;
}

export function formatStandings(res: StandingsResult, maxRows = 20): string {
  if (res.rows.length === 0) {
    return `No standings available for ${res.label} ${res.season}.`;
  }
  const lines: string[] = [];
  lines.push(`${res.season} ${res.label} — table calculated from match results:`);
  const shown = res.rows.slice(0, maxRows);
  shown.forEach((r, i) => lines.push(formatStandingRow(r, i === 0)));
  if (res.rows.length > shown.length) {
    lines.push(`... (${res.rows.length - shown.length} more rows)`);
  }
  for (const n of res.notes) lines.push(`Note: ${n}`);
  return lines.join('\n');
}

export function formatRelegation(res: RelegationResult): string {
  const lines: string[] = [];
  lines.push(`${res.label} ${res.season} — relegation check (inferred):`);
  lines.push('Bottom 4 of the table:');
  for (const r of res.bottom) {
    lines.push(`  ${r.rank}. ${r.team} - ${r.points} pts`);
  }
  if (res.relegated.length === 0) {
    lines.push(`No bottom-4 team is missing from the ${res.nextSeason} table in this dataset.`);
  } else {
    lines.push(`Missing from the ${res.nextSeason} table (likely relegated / did not play next season):`);
    for (const r of res.relegated) lines.push(`  - ${r.team} (${r.points} pts)`);
  }
  lines.push(`Note: ${res.note}`);
  return lines.join('\n');
}

function formatBigWin(w: BigWin): string {
  const date = w.date ?? 'date n/a';
  return `${date}: ${w.home} ${w.homeGoals}-${w.awayGoals} ${w.away} (${w.competition}${w.season !== null ? ` ${w.season}` : ''})`;
}

export function formatDatasetStats(res: DatasetStatsResult): string {
  const lines: string[] = [];
  lines.push(`Dataset statistics [scope: ${res.scopeNote}]`);
  lines.push(`- Matches with a recorded result: ${res.matchesWithResult}`);
  lines.push(`- Total goals: ${res.totalGoals}`);
  lines.push(`- Average goals per match: ${res.avgGoals.toFixed(2)}`);
  lines.push(
    `- Home wins: ${res.homeWins} (${pct(res.homeWinRate)}), Draws: ${res.draws} (${pct(res.drawRate)}), Away wins: ${res.awayWins} (${pct(res.awayWinRate)})`,
  );
  lines.push(`- Goals scored by home teams: ${res.homeGoals}, by away teams: ${res.awayGoals}`);
  if (res.highestScoring) {
    lines.push(`- Highest-scoring match: ${formatBigWin(res.highestScoring)}`);
  }
  if (res.biggestWins.length > 0) {
    lines.push('Biggest victories:');
    res.biggestWins.forEach((w, i) => lines.push(`${i + 1}. ${formatBigWin(w)}`));
  }
  if (res.comparisons) {
    lines.push('Season comparison:');
    for (const c of res.comparisons) {
      lines.push(
        `  ${c.season}: ${c.matches} matches, avg ${c.avgGoals.toFixed(2)} goals/match, home win rate ${pct(c.homeWinRate)}${c.champion ? `, champion: ${c.champion}` : ''}`,
      );
    }
  }
  return lines.join('\n');
}

export function formatRankings(res: RankingResult): string {
  if (res.rows.length === 0) {
    return `No teams match the ranking criteria (metric: ${res.metricLabel}, scope: ${res.scopeNote}).`;
  }
  const lines: string[] = [];
  lines.push(`Team rankings by ${res.metricLabel} [scope: ${res.scopeNote}]`);
  res.rows.forEach((r) => {
    const value =
      res.metric === 'win_rate' || res.metric === 'home_win_rate' || res.metric === 'away_win_rate'
        ? pct(r.value)
        : num(r.value);
    let context = `${r.played} matches, ${r.wins}W ${r.draws}D ${r.losses}L, GF ${r.goalsFor} GA ${r.goalsAgainst}`;
    if (res.metric === 'home_win_rate' || res.metric === 'home_wins') {
      context = `${r.homePlayed} home matches, ${r.homeWins} home wins`;
    } else if (res.metric === 'away_win_rate' || res.metric === 'away_wins') {
      context = `${r.awayPlayed} away matches, ${r.awayWins} away wins`;
    }
    lines.push(`${r.rank}. ${r.team} - ${value} (${context})`);
  });
  return lines.join('\n');
}

/** One player as a compact line. */
export function formatPlayerLine(p: PlayerRecord, rank?: number): string {
  const prefix = rank !== undefined ? `${rank}. ` : '- ';
  const age = p.age !== null ? `, age ${p.age}` : '';
  return `${prefix}${p.name} - Overall: ${p.overall}, Potential: ${p.potential}, Position: ${p.position}, Club: ${p.club || 'free agent'}, Nationality: ${p.nationality}${age}`;
}

export function formatPlayerSearch(res: PlayerSearchResult, emptyMessage?: string): string {
  if (res.total === 0) {
    return emptyMessage ?? 'No players found for the given filters.';
  }
  const lines: string[] = [];
  lines.push(`Players (${res.total} found, showing ${res.shown}) [filters: ${res.filtersNote}]`);
  res.players.forEach((p, i) => lines.push(formatPlayerLine(p, i + 1)));
  if (res.truncated) {
    lines.push(`... (${res.total - res.shown} more players; raise "limit" or narrow the filters)`);
  }
  return lines.join('\n');
}

export function formatPlayerDetails(players: PlayerRecord[]): string {
  if (players.length === 0) {
    return 'No player found with that name.';
  }
  if (players.length > 1) {
    const lines: string[] = [];
    lines.push(`${players.length} players match that name:`);
    players.slice(0, 10).forEach((p, i) => lines.push(formatPlayerLine(p, i + 1)));
    lines.push('(Use the exact name or player ID to get full details for one player.)');
    return lines.join('\n');
  }
  const p = players[0] as PlayerRecord;
  const lines: string[] = [];
  lines.push(`${p.name} (ID ${p.id})`);
  lines.push(`- Nationality: ${p.nationality}, Age: ${p.age ?? 'n/a'}`);
  lines.push(`- Club: ${p.club || 'free agent'}, Position: ${p.position}, Jersey: ${p.jerseyNumber || 'n/a'}`);
  lines.push(`- Overall: ${p.overall}, Potential: ${p.potential}`);
  lines.push(`- Height: ${p.height || 'n/a'}, Weight: ${p.weight || 'n/a'}, Preferred foot: ${p.preferredFoot || 'n/a'}`);
  lines.push(`- Value: ${p.value || 'n/a'}, Wage: ${p.wage || 'n/a'}`);
  if (p.joined) lines.push(`- Joined: ${p.joined}, Contract until: ${p.contractUntil || 'n/a'}`);
  const skills = Object.entries(p.skills).sort((a, b) => b[1] - a[1]);
  if (skills.length > 0) {
    lines.push('- Top attributes:');
    for (const [k, v] of skills.slice(0, 10)) lines.push(`    ${k}: ${v}`);
  }
  const posRatings = Object.entries(p.positionRatings).sort((a, b) => b[1] - a[1]);
  if (posRatings.length > 0) {
    lines.push(`- Best positions (rating): ${posRatings.slice(0, 5).map(([k, v]) => `${k} ${v}`).join(', ')}`);
  }
  return lines.join('\n');
}

export function formatPlayerStats(res: PlayerStatsResult): string {
  const lines: string[] = [];
  lines.push(`Player statistics [filters: ${res.scopeNote}]`);
  lines.push(`- Players: ${res.count}`);
  lines.push(`- Average overall: ${res.avgOverall.toFixed(1)}, average potential: ${res.avgPotential.toFixed(1)}`);
  if (res.avgAge !== null) lines.push(`- Average age: ${res.avgAge.toFixed(1)}`);
  if (res.byClub.length > 0) {
    lines.push('By club:');
    for (const c of res.byClub.slice(0, 25)) {
      const top = c.topPlayer ? `, top: ${c.topPlayer.name} (${c.topPlayer.overall})` : '';
      lines.push(`  - ${c.club}: ${c.count} player(s), avg rating: ${c.avgOverall.toFixed(0)}${top}`);
    }
  }
  if (res.byNationality.length > 1) {
    lines.push('By nationality (top 10):');
    for (const n of res.byNationality.slice(0, 10)) {
      lines.push(`  - ${n.nationality}: ${n.count}`);
    }
  }
  if (res.top.length > 0) {
    lines.push('Top players:');
    res.top.forEach((p, i) => lines.push(formatPlayerLine(p, i + 1)));
  }
  if (res.note) lines.push(`Note: ${res.note}`);
  return lines.join('\n');
}

export function formatDataOverview(store: DataStore): string {
  const lines: string[] = [];
  lines.push('Brazilian Soccer MCP — data sources');
  lines.push(`Loaded in ${store.loadTimeMs} ms from ${store.dataDir}`);
  lines.push(
    `Totals: ${store.matches.length} match rows across files, ${store.canonical.length} canonical (de-duplicated) matches, ${store.players.length} players, ${store.teamDisplay.size} distinct team keys.`,
  );
  lines.push('');
  for (const s of store.sources) {
    lines.push(`- ${s.label}`);
    lines.push(`    file: data/kaggle/${s.file} | rows: ${s.rows} | seasons: ${s.seasons}`);
    lines.push(`    license: ${s.license}`);
    for (const n of s.notes) lines.push(`    note: ${n}`);
  }
  lines.push('');
  lines.push(
    'Team names are normalised across files (accents, state suffixes like "-SP"/" - RJ", club-type words), and dates from all formats (ISO, DD/MM/YYYY) are converted to ISO. Matches with "NA" goals are kept but excluded from statistics.',
  );
  return lines.join('\n');
}

export function formatDerbies(list: Array<{ a: string; b: string; name: string; matches: number }>): string {
  const lines: string[] = [];
  lines.push('Traditional derbies tracked by this server:');
  for (const d of list) {
    lines.push(`- ${d.name}: ${d.a} vs ${d.b} — ${d.matches} match(es) in dataset`);
  }
  lines.push('Use search_matches with derby_only=true (plus season/date filters) to list derby matches.');
  return lines.join('\n');
}