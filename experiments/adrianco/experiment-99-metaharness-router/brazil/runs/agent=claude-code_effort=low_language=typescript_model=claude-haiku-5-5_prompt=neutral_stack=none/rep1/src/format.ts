/** Human/LLM-readable text rendering of query results. */
import type { Match, Player } from "./types.js";
import type { HeadToHead, MatchStats, StandingRow, TeamRecord } from "./queries.js";

export function formatMatchLine(m: Match): string {
  const round = m.round ? `, Round ${m.round}` : m.stage ? `, ${m.stage}` : "";
  return `- ${m.date}: ${m.home} ${m.homeGoals}-${m.awayGoals} ${m.away} (${m.competition}${round})`;
}

export function formatMatches(total: number, matches: Match[]): string {
  if (total === 0) return "No matches found for those criteria.";
  const lines = matches.map(formatMatchLine);
  if (total > matches.length) lines.push(`- ... (${total - matches.length} more matches in dataset)`);
  return `${total} match(es) found:\n${lines.join("\n")}`;
}

export function formatTeamRecord(r: TeamRecord, label: string): string {
  if (r.played === 0) return `${r.team}: no matches for ${label}.`;
  return [
    `${r.team} record (${label}):`,
    `- Matches: ${r.played}`,
    `- Wins: ${r.wins}, Draws: ${r.draws}, Losses: ${r.losses}`,
    `- Goals For: ${r.goalsFor}, Goals Against: ${r.goalsAgainst}`,
    `- Win rate: ${r.winRate}%`,
  ].join("\n");
}

export function formatHeadToHead(h: HeadToHead): string {
  const lines = [
    `${h.teamA} vs ${h.teamB} head-to-head in dataset:`,
    `${h.teamA} ${h.winsA} wins, ${h.teamB} ${h.winsB} wins, ${h.draws} draws (${h.played} matches)`,
  ];
  const recent = h.matches.slice(0, 10);
  if (recent.length) lines.push("Most recent:", ...recent.map(formatMatchLine));
  return lines.join("\n");
}

export function formatStandings(rows: StandingRow[], title: string): string {
  if (rows.length === 0) return `No standings available for ${title}.`;
  const lines = rows.map(
    (r) =>
      `${r.position}. ${r.team} - ${r.points} pts (${r.wins}W, ${r.draws}D, ${r.losses}L; GF ${r.goalsFor}, GA ${r.goalsAgainst}, GD ${r.goalDiff > 0 ? "+" : ""}${r.goalDiff})`,
  );
  return `${title} (calculated from matches):\n${lines.join("\n")}`;
}

export function formatMatchStats(s: MatchStats, title: string): string {
  if (s.matches === 0) return `No matches found for ${title}.`;
  const lines = [
    `${title}:`,
    `- Matches: ${s.matches}`,
    `- Average goals per match: ${s.averageGoalsPerMatch}`,
    `- Home win rate: ${s.homeWinRate}%, Draw rate: ${s.drawRate}%, Away win rate: ${s.awayWinRate}%`,
  ];
  if (s.biggestWins.length) {
    lines.push("Biggest wins:");
    lines.push(...s.biggestWins.map(formatMatchLine));
  }
  return lines.join("\n");
}

export function formatPlayers(players: Player[], total: number): string {
  if (players.length === 0) return "No players found for those criteria.";
  const lines = players.map(
    (p, i) =>
      `${i + 1}. ${p.name} - Overall: ${p.overall}, Potential: ${p.potential}, Position: ${p.position}, Club: ${p.club}, Nationality: ${p.nationality}, Age: ${p.age}`,
  );
  const more = total > players.length ? `\n(${total - players.length} more not shown)` : "";
  return `${total} player(s) found:\n${lines.join("\n")}${more}`;
}
