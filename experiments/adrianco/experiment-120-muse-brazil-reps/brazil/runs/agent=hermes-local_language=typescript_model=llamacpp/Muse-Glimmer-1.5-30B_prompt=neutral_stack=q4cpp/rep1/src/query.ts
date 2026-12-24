import { SoccerData } from "./data";
import type { Match } from "./types";
import { fmtMatch, fmtPlayer, fmtStats, fmtStanding, j } from "./format";
import { stripAccents, normalizeTeamName } from "./normalize";

/**
 * Deterministic natural-language router. Resolves team names against the
 * actual names present in the data (longest match first), then applies
 * intent patterns. Falls back to a structured "no match" answer rather
 * than guessing. Handles the sample questions in TASK.md.
 */
export function answerQuestion(data: SoccerData, question: string): { text: string; data: unknown } {
  const q = question.trim();
  const lower = stripAccents(q).toLowerCase();

  // Known team display names present in match data (longest first for greedy match).
  const names = new Map<string, string>();
  for (const m of data.matches) { names.set(m.homeTeam, m.homeTeam); names.set(m.awayTeam, m.awayTeam); }
  const known = [...names.keys()].sort((a, b) => b.length - a.length);
  const found: string[] = [];
  const esc = (x: string) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const alt = known.flatMap(n => [esc(n), esc(stripAccents(n))]).filter((v, i, a) => a.indexOf(v) === i).join("|");
  if (alt) {
    const re = new RegExp(`\\b(${alt})\\b`, "gi");
    for (const m of q.matchAll(re)) {
      const hit = known.find(n => normalizeTeamName(n) === normalizeTeamName(m[1]));
      if (hit && !found.some(f => normalizeTeamName(f) === normalizeTeamName(hit))) found.push(hit);
    }
  }
  const season = /(\b20\d{2}\b)/.exec(q)?.[1];
  const competition = /libertadores/i.test(q) ? "Copa Libertadores"
    : /copa do brasil/i.test(q) ? "Copa do Brasil"
    : /brasileirao|serie a/i.test(q) ? "Brasileirão" : undefined;

  const t = (s: string) => s;

  if (/what was the score/i.test(lower)) {
    return { text: "I need the two teams to look up a score — e.g. \"What was the score of Flamengo vs Corinthians?\" or \"When did Flamengo last play Corinthians?\".", data: { hint: "needs teams" } };
  }
  if (/biggest wins|biggest victories|highest[- ]scoring/i.test(lower)) {
    const rows = data.biggestWins({ competition, season: season ? +season : undefined, limit: 10 });
    return { text: `Biggest victories${competition ? ` in ${competition}` : ""}${season ? ` ${season}` : ""}:\n` + rows.map((m, i) => `${i + 1}. ${m.date}: ${m.homeTeam} ${m.homeGoals}-${m.awayGoals} ${m.awayTeam} (${m.competitionCanonical})`).join("\n"),
      data: rows };
  }
  if (/average goals per match|goals per match/i.test(lower)) {
    const s = data.competitionStats(competition, season ? +season : undefined);
    return { text: `Average goals per match${competition ? ` in ${competition}` : ""}${season ? ` ${season}` : ""}: ${s.averageGoalsPerMatch} (${s.matches} matches, home win rate ${s.homeWinRate}%)`, data: s };
  }
  if (/best (home|away) record/i.test(lower)) {
    const side = /away/i.test(lower) ? "away" : "home";
    const rows = data.bestRecord(side);
    return { text: `Best ${side} record (min 10 ${side} matches):\n` + rows.slice(0, 5).map(fmtStats).join("\n"), data: rows };
  }
  if (/bracket|knockout/i.test(lower) && season) {
    const rows = data.searchMatches({ competition, season: +season, limit: 1000 });
    const byStage = new Map<string, Match[]>();
    for (const m of rows) byStage.set(m.stage ?? m.round ? `Round ${m.round}` : "—", [...(byStage.get(m.stage ?? `Round ${m.round}`) ?? []), m]);
    return { text: `${competition ?? "Competition"} ${season} bracket (${rows.length} matches):\n` +
      [...byStage.entries()].map(([stage, ms]) => `${stage}: ${ms.length} matches`).join("\n") + "\n" + rows.slice(0, 15).map(fmtMatch).join("\n"), data: rows };
  }
  if (/standings|who won|final standings|champion|relegated/i.test(lower) && season) {
    const rows = data.standings(competition ?? "Brasileirão", +season);
    if (!rows.length) return { text: `No standings available for ${competition ?? "Brasileirão"} ${season}.`, data: [] };
    const champion = /who won/i.test(lower) ? `\nChampion: ${rows[0].team} (${rows[0].points} pts).` : "";
    return { text: `${competition ?? "Brasileirão"} ${season} standings:\n${fmtStanding(rows.slice(0, 10))}${champion}`, data: rows };
  }
  if (/top (brazilian )?players|highest[- ]rated (brazilian )?players|who are the top/i.test(lower) && /brazil/i.test(lower)) {
    const rows = data.topBrazilian(10);
    return { text: "Top-rated Brazilian players:\n" + rows.map((p, i) => `${i + 1}. ${fmtPlayer(p)}`).join("\n"), data: rows };
  }
  if (/brazilian players (at|in) brazilian clubs|brazilian players at/i.test(lower)) {
    const rows = data.brazilianAtBrazilianClubs();
    return { text: rows.map(r => `${r.club}: ${r.players} players (avg rating ${r.avgOverall})`).join("\n"), data: rows };
  }
  if (/forwards? from|forwards? at|forwards? for/i.test(lower) && found[0]) {
    const rows = data.forwards(found[0]);
    return { text: `Forwards at ${found[0]} (${rows.length}):\n` + rows.map(fmtPlayer).join("\n"), data: rows };
  }
  if (/players (play for|at|for)|which players/i.test(lower) && found[0]) {
    const rows = data.playersByClub(found[0]);
    return { text: `Players at ${found[0]} (${rows.length} shown):\n` + rows.map(fmtPlayer).join("\n"), data: rows };
  }
  if (/highest[- ]rated players at|top[- ]rated players at|top[- ]rated players for/i.test(lower) && found[0]) {
    const rows = data.playersByClub(found[0], 10);
    return { text: `Top-rated players at ${found[0]}:\n` + rows.map((p, i) => `${i + 1}. ${fmtPlayer(p)}`).join("\n"), data: rows };
  }
  if (/who is|tell me about/i.test(lower)) {
    const rows = data.searchPlayers({ limit: 5 });
    const hit = rows.find(p => lower.includes(stripAccents(p.name).toLowerCase())) ??
      data.searchPlayers({ name: q.replace(/^(who is|tell me about)\s+/i, ""), limit: 5 })[0];
    return hit ? { text: fmtPlayer(hit), data: hit } : { text: `No player found matching "${q}".`, data: [] };
  }
  if (/last play|most recent match|last match/i.test(lower) && found.length >= 2) {
    const m = data.lastMatch(found[0], found[1]);
    return m ? { text: `Most recent ${found[0]} vs ${found[1]}: ${fmtMatch(m)}`, data: m }
             : { text: `No matches between ${found[0]} and ${found[1]} in the dataset.`, data: null };
  }
  if (/(head[- ]to[- ]head|compare)/i.test(lower) && found.length >= 2) {
    const h = data.headToHead(found[0], found[1]);
    return { text: `${found[0]} vs ${found[1]} head-to-head (${h.matches.length} matches): ${found[0]} ${h.winsA} wins, ${found[1]} ${h.winsB} wins, ${h.draws} draws; goals ${h.goalsA}-${h.goalsB}.\n` + h.matches.slice(-10).map(fmtMatch).join("\n"), data: h };
  }
  if (/matches between|vs\.?|versus/i.test(lower) && found.length >= 2) {
    const rows = data.searchMatches({ team: found[0], team2: found[1], limit: 20 });
    return { text: `${found[0]} vs ${found[1]}: ${rows.length} matches shown.\n` + rows.map(fmtMatch).join("\n"), data: rows };
  }
  if (/derbies/i.test(lower)) {
    const rows = data.derbies({ season: season ? +season : undefined, limit: 20 });
    return { text: `Derbies${season ? ` in ${season}` : ""} (${rows.length} shown):\n` + rows.map(fmtMatch).join("\n"), data: rows };
  }
  if (/competitions has|competitions.*played|played in/i.test(lower) && found[0]) {
    const rows = data.competitionsForTeam(found[0]);
    return { text: `${found[0]} competitions: ` + rows.map(r => `${r.competition} (${r.matches})`).join(", "), data: rows };
  }
  if (/home record/i.test(lower) && found[0]) {
    const s = data.teamStats(found[0], { competition, season: season ? +season : undefined, homeOnly: true });
    return { text: `${fmtStats(s)} (home only${competition ? `, ${competition}` : ""}${season ? ` ${season}` : ""})`, data: s };
  }
  if (/scored the most|most goals/i.test(lower) && season) {
    const rows = data.mostGoals(competition ?? "Brasileirão", +season);
    return { text: `Most goals in ${competition ?? "Brasileirão"} ${season}:\n` + rows.slice(0, 5).map(fmtStats).join("\n"), data: rows };
  }
  if (/(matches did|played).*(in|\d{4})|show me all.*matches|find all.*matches/i.test(lower) && found[0]) {
    const rows = data.searchMatches({ team: found[0], competition, season: season ? +season : undefined, limit: 20 });
    return { text: `${found[0]} matches${season ? ` in ${season}` : ""}${competition ? ` (${competition})` : ""}: ${rows.length} shown.\n` + rows.map(fmtMatch).join("\n"), data: rows };
  }
  if (/finals/i.test(lower)) {
    const rows = data.searchMatches({ competition, stage: "final", limit: 20 });
    return { text: `Finals (${rows.length} shown):\n` + rows.map(fmtMatch).join("\n"), data: rows };
  }
  if (found[0]) {
    const s = data.teamStats(found[0], { competition, season: season ? +season : undefined });
    return { text: `${fmtStats(s)}${competition || season ? ` (${competition ?? "all competitions"}${season ? ` ${season}` : ""})` : ""}`, data: s };
  }
  if (/brazilian players|all brazilian/i.test(lower)) {
    const rows = data.topBrazilian(20);
    return { text: `Brazilian players in dataset (top rated, ${rows.length} shown):\n` + rows.map(fmtPlayer).join("\n"), data: rows };
  }
  return { text: `I could not determine an intent for "${q}". Try e.g. "Flamengo vs Fluminense", "Who won the 2019 Brasileirão?", "Top Brazilian players", or "Corinthians home record in 2022".`, data: { hint: "unrecognised question" } };
}
export { j as _unused };
