import type { Match, Player, StandingRow, TeamStats } from "./types";

export function fmtMatch(m: Match): string {
  const score = m.homeGoals == null ? "?" : `${m.homeGoals}-${m.awayGoals}`;
  const extra = m.round ? `Round ${m.round}` : m.stage ? m.stage : "";
  return `- ${m.date ?? "unknown date"}: ${m.homeTeam} ${score} ${m.awayTeam} (${m.competitionCanonical}${extra ? " " + extra : ""}, source: ${m.source})`;
}
export function fmtStats(s: TeamStats): string {
  return `${s.team}: ${s.matches} matches, ${s.wins}W ${s.draws}D ${s.losses}L, ${s.goalsFor} GF / ${s.goalsAgainst} GA, win rate ${s.winRate}%`;
}
export function fmtStanding(rows: StandingRow[]): string {
  return rows.map(r => `${r.position}. ${r.team} - ${r.points} pts (${r.wins}W, ${r.draws}D, ${r.losses}L) GD ${r.goalDifference >= 0 ? "+" : ""}${r.goalDifference}`).join("\n");
}
export function fmtPlayer(p: Player): string {
  return `${p.name} - Overall: ${p.overall ?? "?"}, Potential: ${p.potential ?? "?"}, Position: ${p.position}, Club: ${p.club || "?"}, Nationality: ${p.nationality}${p.age != null ? `, Age: ${p.age}` : ""}`;
}
export function textResult(text: string, data: unknown) {
  return { content: [{ type: "text", text }], structuredContent: data, isError: false };
}
export function errorResult(msg: string) {
  return { content: [{ type: "text", text: `Error: ${msg}` }], isError: true };
}
export const j = (v: unknown) => JSON.stringify(v, null, 2);
