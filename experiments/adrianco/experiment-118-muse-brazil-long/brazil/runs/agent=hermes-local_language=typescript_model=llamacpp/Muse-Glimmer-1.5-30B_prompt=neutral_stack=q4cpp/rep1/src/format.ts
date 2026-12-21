import type { Match, Player } from "./loaders.js";
import type { SoccerStore, StandingRow, TeamStats } from "./store.js";
import { normalizeText, canonicalCompetition } from "./normalize.js";

export function fmtMatch(m: Match): string {
  const meta = [m.competition, m.season ? `Season ${m.season}` : null, m.round != null ? `Round ${m.round}` : null, m.stage ?? null].filter(Boolean).join(" ");
  return `${m.date ?? "????-??-??"}: ${m.homeTeam} ${m.homeGoal ?? "?"}-${m.awayGoal ?? "?"} ${m.awayTeam} (${meta})`;
}
export function fmtPlayer(p: Player): string {
  return `${p.name} - Overall: ${p.overall ?? "?"}, Potential: ${p.potential ?? "?"}, Position: ${p.position ?? "?"}, Club: ${p.club ?? "?"}, Nationality: ${p.nationality ?? "?"}`;
}
const pct = (x: number) => `${(x * 100).toFixed(1)}%`;
export function fmtTeamStats(s: TeamStats): string {
  return `${s.team} (${s.venue}, ${s.competition ?? "all competitions"}${s.season ? ` ${s.season}` : ""}):\n- Matches: ${s.matches}\n- Wins: ${s.wins}, Draws: ${s.draws}, Losses: ${s.losses}\n- Goals For: ${s.goalsFor}, Goals Against: ${s.goalsAgainst}\n- Points: ${s.points}\n- Win rate: ${pct(s.winRate)}`;
}
export function fmtStandings(competition: string, season: number, rows: StandingRow[]): string {
  const head = `${season} ${competition} Standings (calculated from matches):`;
  return [head, ...rows.map((r, i) => `${i + 1}. ${r.team} - ${r.points} pts (${r.wins}W, ${r.draws}D, ${r.losses}L) GD ${r.goalDifference > 0 ? "+" : ""}${r.goalDifference}${i === 0 ? " - Champion" : ""}`)].join("\n");
}
export function fmtHeadToHead(a: string, b: string, res: ReturnType<SoccerStore["headToHead"]>): string {
  const lines = [`${a} vs ${b}:`, ...res.matches.map(fmtMatch), "",
    `Head-to-head in dataset: ${a} ${res.aWins} wins, ${b} ${res.bWins} wins, ${res.draws} draws (${res.aGoals}-${res.bGoals} goals)`];
  return lines.join("\n");
}

/** Natural-language router: extracts year, competition, team names (longest known-team match first). */
export function answerQuestion(store: SoccerStore, question: string): string {
  const q = question.trim(); const low = normalizeText(q);
  const year = /\b(19|20)\d{2}\b/.exec(q)?.[0] ? Number(/\b(19|20)\d{2}\b/.exec(q)![0]) : null;
  const competition = ["libertadores", "copa do brasil", "serie b", "serie c", "brasileirao", "serie a", "brasileiro"]
    .find(k => low.includes(k)) ? canonicalCompetition((["libertadores", "copa do brasil", "serie b", "serie c", "brasileirao", "serie a", "brasileiro"].find(k => low.includes(k))!)) : undefined;
  const teams = store.teams
    .filter(t => low.includes(normalizeText(t)))
    .sort((a, b) => normalizeText(b).length - normalizeText(a).length);
  const players = store.searchPlayers({ limit: 1000 });
  const playerHit = players.find(p => low.includes(normalizeText(p.name)) || (p.name.includes(". ") && low.includes(normalizeText(p.name.split(". ")[1] ?? ""))));

  if (/standings|table|who won|champion|ligue|classificacao/.test(low) && year) {
    const rows = store.standings(competition ?? "Brasileirão", year);
    return rows.length ? fmtStandings(competition ?? "Brasileirão", year, rows.slice(0, 10)) : `No standings data for ${competition ?? "Brasileirão"} ${year}.`;
  }
  if (teams.length >= 2 && (/vs|versus|head.to.head|last|compare/.test(low))) {
    const [a, b] = teams.slice(0, 2);
    if (/\blast\b/.test(low)) {
      const m = store.lastMatchBetween(a, b);
      return m ? `Last match between ${a} and ${b}: ${fmtMatch(m)}` : `No matches between ${a} and ${b} in the dataset.`;
    }
    const res = store.headToHead(a, b, { competition, season: year ?? undefined });
    return res.matches.length ? fmtHeadToHead(a, b, res) : `No matches between ${a} and ${b} in the dataset.`;
  }
  if (/derb/.test(low)) {
    const d = store.derbies({ season: year ?? undefined, limit: 10 });
    return d.length ? `Derbies${year ? ` in ${year}` : ""}:\n${d.map(fmtMatch).join("\n")}` : `No derbies found${year ? ` in ${year}` : ""}.`;
  }
  if (/biggest|biggest wins|highest.scoring/.test(low)) {
    const wins = store.biggestWins({ competition, season: year ?? undefined, limit: 5 });
    return `Biggest victories${competition ? ` in ${competition}` : ""}${year ? ` ${year}` : ""}:\n${wins.map((m, i) => `${i + 1}. ${fmtMatch(m)}`).join("\n")}`;
  }
  if (/average goals|goals per match/.test(low)) {
    const s = store.competitionStats(competition, year ?? undefined);
    return `Average goals per match${competition ? ` in ${competition}` : ""}${year ? ` ${year}` : ""}: ${s.averageGoalsPerMatch.toFixed(2)} (from ${s.matches} matches, home win rate ${pct(s.homeWinRate)})`;
  }
  if (/best away|away record/.test(low)) {
    const r = store.bestAwayRecord(competition, year ?? undefined);
    return r ? `Best away record: ${r.team} (${pct(r.winRate)} win rate, ${r.wins}/${r.matches} matches)` : "Not enough away matches to determine a best away record.";
  }
  if (/most goals|scored the most|top.scoring/.test(low) && year) {
    const r = store.topScoringTeam(competition ?? "Brasileirão", year);
    return r ? `${r.team} scored the most goals in ${competition ?? "Brasileirão"} ${year}: ${r.goals} goals.` : `No data for ${competition ?? "Brasileirão"} ${year}.`;
  }
  if (/which players|players (play|at|for)|highest.rated|top.*players|brazilian players|forwards|midfielders|defenders|goalkeepers/.test(low)) {
    const isBrazilian = /brazil|brazilian|brasile/.test(low);
    const posGroup = /forwards?/.test(low) ? "forward" : /midfield/.test(low) ? "midfielder" : /defend/.test(low) ? "defender" : /goalkeep/.test(low) ? "goalkeeper" : undefined;
    const res = store.searchPlayers({ nationality: isBrazilian ? "Brazil" : undefined, club: teams[0] ?? undefined, positionGroup: posGroup, limit: 10 });
    return res.length ? res.map((p, i) => `${i + 1}. ${fmtPlayer(p)}`).join("\n") : "No matching players found.";
  }
  if (playerHit) return `Player: ${fmtPlayer(playerHit)}`;
  if (/competitions/.test(low) && teams[0]) {
    return `${teams[0]} has played in: ${store.competitionsForTeam(teams[0]).join(", ")}`;
  }
  if (teams[0] && year && /home/.test(low)) return fmtTeamStats(store.teamStats(teams[0], { season: year, venue: "home", competition }));
  if (teams[0]) {
    const res = store.searchMatches({ team: teams[0], season: year ?? undefined, competition, limit: 10, sort: "asc" });
    if (res.length) return `${teams[0]} matches${year ? ` in ${year}` : ""}:\n${res.map(fmtMatch).join("\n")}`;
    return `No matches found for ${teams[0]}${year ? ` in ${year}` : ""}.`;
  }
  if (/compare.*\d{4}.*\d{4}/.test(low)) {
    const years = [...q.matchAll(/\b(19|20)\d{2}\b/g)].map(m => Number(m[0]));
    if (years.length >= 2) {
      const c = store.seasonComparison(years[0], years[1], competition);
      return `Season comparison (${competition ?? "all competitions"}):\n${years[0]}: ${c[years[0]].matches} matches, ${c[years[0]].averageGoalsPerMatch.toFixed(2)} goals/match, home win rate ${pct(c[years[0]].homeWinRate)}\n${years[1]}: ${c[years[1]].matches} matches, ${c[years[1]].averageGoalsPerMatch.toFixed(2)} goals/match, home win rate ${pct(c[years[1]].homeWinRate)}`;
    }
  }
  return `I couldn't interpret that question. Try e.g. "Show me all Flamengo vs Fluminense matches", "Who won the 2019 Brasileirão?", "What is Corinthians' home record in 2022?", "Find all Brazilian players", or "Which team scored the most goals in Serie A 2023?"`;
}
