/**
 * Query engine over loaded Match[] / Player[]. Pure functions over injected
 * data so tests can use small fixtures; the MCP tools and CLI are thin
 * wrappers. All team matching uses normalizeTeam, so suffix/accent/full-name
 * variants all work.
 */
import { normalizeTeam, foldText, normalizeCompetition, positionGroup, DERBIES } from "./normalize.js";
import type { Match, Player, MatchQuery, TeamStats, StandingRow } from "./types.js";

export class SoccerQuery {
  constructor(readonly matches: Match[], readonly players: Player[]) {}

  competitions(): string[] {
    return [...new Set(this.matches.map((m) => m.competition))].sort();
  }

  seasons(competition?: string): number[] {
    const set = new Set<number>();
    for (const m of this.matches) {
      if (m.season != null && (!competition || m.competition === normalizeCompetition(competition))) set.add(m.season);
    }
    return [...set].sort((a, b) => a - b);
  }

  private inRange(m: Match, q: MatchQuery): boolean {
    if (q.from && (m.dateIso == null || m.dateIso < q.from)) return false;
    if (q.to && (m.dateIso == null || m.dateIso > q.to)) return false;
    return true;
  }

  searchMatches(q: MatchQuery): Match[] {
    const teamId = q.team ? normalizeTeam(q.team) : "";
    const homeId = q.homeTeam ? normalizeTeam(q.homeTeam) : "";
    const awayId = q.awayTeam ? normalizeTeam(q.awayTeam) : "";
    const oppId = q.opponent ? normalizeTeam(q.opponent) : "";
    const comp = q.competition ? normalizeCompetition(q.competition) : "";
    const out = this.matches.filter((m) => {
      if (teamId && m.homeId !== teamId && m.awayId !== teamId) return false;
      if (homeId && m.homeId !== homeId) return false;
      if (awayId && m.awayId !== awayId) return false;
      if (teamId && oppId && !((m.homeId === teamId && m.awayId === oppId) || (m.homeId === oppId && m.awayId === teamId))) return false;
      if (comp && m.competition !== comp) return false;
      if (q.season != null && m.season !== q.season) return false;
      if (q.round != null && m.round !== q.round) return false;
      if (q.stage && (m.stage ?? "").toLowerCase() !== q.stage.toLowerCase()) return false;
      return this.inRange(m, q);
    }).sort((a, b) => (a.date?.getTime() ?? 0) - (b.date?.getTime() ?? 0));
    const offset = q.offset ?? 0;
    return q.limit == null ? out.slice(offset) : out.slice(offset, offset + q.limit);
  }

  /** All matches between two teams (either orientation), plus summary. */
  headToHead(a: string, b: string, q: Omit<MatchQuery, "team" | "opponent"> = {}): { matches: Match[]; aWins: number; bWins: number; draws: number; aGoals: number; bGoals: number } {
    const aId = normalizeTeam(a), bId = normalizeTeam(b);
    const matches = this.searchMatches({ ...q, team: a, opponent: b });
    let aWins = 0, bWins = 0, draws = 0, aGoals = 0, bGoals = 0;
    for (const m of matches) {
      if (m.homeGoals == null || m.awayGoals == null) continue;
      const aHome = m.homeId === aId;
      const ag = aHome ? m.homeGoals : m.awayGoals;
      const bg = aHome ? m.awayGoals : m.homeGoals;
      aGoals += ag; bGoals += bg;
      if (ag > bg) aWins++; else if (bg > ag) bWins++; else draws++;
    }
    return { matches, aWins, bWins, draws, aGoals, bGoals };
  }

  latestMatch(a: string, b?: string, q: Omit<MatchQuery, "team" | "opponent"> = {}): Match | null {
    const ms = this.searchMatches(b ? { ...q, team: a, opponent: b } : { ...q, team: a });
    return ms.length ? ms[ms.length - 1] : null;
  }

  teamStats(team: string, opts: { competition?: string; season?: number; venue?: "home" | "away" | "all"; from?: string; to?: string } = {}): TeamStats {
    const id = normalizeTeam(team);
    const venue = opts.venue ?? "all";
    let matches = 0, wins = 0, draws = 0, losses = 0, gf = 0, ga = 0;
    for (const m of this.searchMatches({ team, competition: opts.competition, season: opts.season, from: opts.from, to: opts.to })) {
      if (m.homeGoals == null || m.awayGoals == null) continue;
      const isHome = m.homeId === id;
      if (venue === "home" && !isHome) continue;
      if (venue === "away" && isHome) continue;
      const for_ = isHome ? m.homeGoals : m.awayGoals;
      const against = isHome ? m.awayGoals : m.homeGoals;
      matches++; gf += for_; ga += against;
      if (for_ > against) wins++; else if (for_ === against) draws++; else losses++;
    }
    return {
      team, teamId: id, competition: opts.competition ? normalizeCompetition(opts.competition) : null,
      season: opts.season ?? null, venue, matches, wins, draws, losses,
      goalsFor: gf, goalsAgainst: ga,
      winRate: matches ? Math.round((wins / matches) * 1000) / 10 : 0,
    };
  }

  /** Best team by win-rate (or goals) for a venue/competition/season. */
  bestTeam(opts: { competition?: string; season?: number; venue?: "home" | "away" } = {}): { teamId: string; stats: TeamStats } | null {
    const venue = opts.venue ?? "home";
    const ids = new Set<string>();
    for (const m of this.matches) {
      if (opts.competition && m.competition !== normalizeCompetition(opts.competition)) continue;
      if (opts.season != null && m.season !== opts.season) continue;
      ids.add(m.homeId); ids.add(m.awayId);
    }
    let best: { teamId: string; stats: TeamStats } | null = null;
    for (const id of ids) {
      const stats = this.teamStats(id, { ...opts, venue });
      if (stats.matches >= 3 && (!best || stats.winRate > best.stats.winRate || (stats.winRate === best.stats.winRate && stats.goalsFor > best.stats.goalsFor))) {
        best = { teamId: id, stats };
      }
    }
    return best;
  }

  /** Standings calculated from match results (3/1/0), GD then GF then wins. */
  standings(competition: string, season: number, limit?: number): StandingRow[] {
    const comp = normalizeCompetition(competition);
    const table = new Map<string, StandingRow & { _names: Map<string, number> }>();
    for (const m of this.matches) {
      if (m.competition !== comp || m.season !== season || m.homeGoals == null || m.awayGoals == null) continue;
      for (const [id, raw, gf, ga] of [[m.homeId, m.homeTeam, m.homeGoals, m.awayGoals], [m.awayId, m.awayTeam, m.awayGoals, m.homeGoals]] as const) {
        let row = table.get(id);
        if (!row) {
          row = { rank: 0, teamId: id, team: raw, played: 0, wins: 0, draws: 0, losses: 0, goalsFor: 0, goalsAgainst: 0, goalDifference: 0, points: 0, _names: new Map() };
          table.set(id, row);
        }
        row._names.set(raw, (row._names.get(raw) ?? 0) + 1);
        row.played++; row.goalsFor += gf; row.goalsAgainst += ga; row.goalDifference = row.goalsFor - row.goalsAgainst;
        if (gf > ga) { row.wins++; row.points += 3; } else if (gf === ga) { row.draws++; row.points += 1; } else row.losses++;
      }
    }
    const rows = [...table.values()].map(({ _names, ...r }) => ({
      ...r, team: [..._names.entries()].sort((a, b) => b[1] - a[1])[0][0],
    })).sort((a, b) => b.points - a.points || b.goalDifference - a.goalDifference || b.goalsFor - a.goalsFor || b.wins - a.wins || a.team.localeCompare(b.team));
    rows.forEach((r, i) => { r.rank = i + 1; });
    return limit == null ? rows : rows.slice(0, limit);
  }

  competitionsForTeam(team: string): Record<string, number> {
    const out: Record<string, number> = {};
    for (const m of this.searchMatches({ team })) out[m.competition] = (out[m.competition] ?? 0) + 1;
    return out;
  }

  derbies(opts: { season?: number; competition?: string; from?: string; to?: string } = {}): Match[] {
    const pairs = new Set(DERBIES.map(([a, b]) => [a, b].sort().join("|")));
    return this.searchMatches(opts).filter((m) => pairs.has([m.homeId, m.awayId].sort().join("|")));
  }

  /** Biggest wins (by goal margin, then total goals), optionally filtered. */
  biggestWins(opts: { competition?: string; season?: number; limit?: number } = {}): Match[] {
    const { limit, ...rest } = opts;
    const ms = this.searchMatches(rest).filter((m) => m.homeGoals != null && m.awayGoals != null);
    return ms.sort((a, b) => Math.abs((b.homeGoals ?? 0) - (b.awayGoals ?? 0)) - Math.abs((a.homeGoals ?? 0) - (a.awayGoals ?? 0))
      || ((b.homeGoals ?? 0) + (b.awayGoals ?? 0)) - ((a.homeGoals ?? 0) + (a.awayGoals ?? 0))
      || (a.date?.getTime() ?? 0) - (b.date?.getTime() ?? 0))
      .slice(0, limit ?? 10);
  }

  averageGoals(competition?: string, season?: number): { matches: number; averageGoalsPerMatch: number; homeWinRate: number; drawRate: number; awayWinRate: number } {
    const ms = this.searchMatches({ competition, season }).filter((m) => m.homeGoals != null && m.awayGoals != null);
    const pct = (n: number) => ms.length ? Math.round((n / ms.length) * 1000) / 10 : 0;
    return {
      matches: ms.length,
      averageGoalsPerMatch: ms.length ? Math.round((ms.reduce((s, m) => s + (m.homeGoals ?? 0) + (m.awayGoals ?? 0), 0) / ms.length) * 100) / 100 : 0,
      homeWinRate: pct(ms.filter((m) => (m.homeGoals ?? 0) > (m.awayGoals ?? 0)).length),
      drawRate: pct(ms.filter((m) => m.homeGoals === m.awayGoals).length),
      awayWinRate: pct(ms.filter((m) => (m.awayGoals ?? 0) > (m.homeGoals ?? 0)).length),
    };
  }

  /** Aggregate comparison for one competition across seasons. */
  compareSeasons(competition: string, seasons: number[]): Array<{ season: number; matches: number; averageGoalsPerMatch: number; homeWinRate: number; champion: string | null; championPoints: number | null }> {
    return seasons.map((season) => {
      const avg = this.averageGoals(competition, season);
      const table = this.standings(competition, season);
      return { season, ...avg, champion: table[0]?.team ?? null, championPoints: table[0]?.points ?? null };
    });
  }

  // ---- Players ----

  searchPlayers(q: { name?: string; nationality?: string; club?: string; position?: string; positionGroup?: string; minOverall?: number; limit?: number } = {}): Player[] {
    const nameF = q.name ? foldText(q.name) : "";
    const natF = q.nationality ? foldText(q.nationality) : "";
    const clubId = q.club ? normalizeTeam(q.club) : "";
    const out = this.players.filter((p) => {
      if (nameF && !foldText(p.name).includes(nameF)) return false;
      if (natF && foldText(p.nationality ?? "") !== natF) return false;
      if (clubId && p.clubId !== clubId) return false;
      if (q.position && p.position !== q.position.toUpperCase()) return false;
      if (q.positionGroup && positionGroup(p.position) !== q.positionGroup) return false;
      if (q.minOverall != null && (p.overall ?? -1) < q.minOverall) return false;
      return true;
    }).sort((a, b) => (b.overall ?? 0) - (a.overall ?? 0) || a.name.localeCompare(b.name));
    return q.limit == null ? out : out.slice(0, q.limit);
  }

  topPlayers(q: { nationality?: string; club?: string; limit?: number } = {}): Player[] {
    return this.searchPlayers({ ...q, limit: q.limit ?? 10 });
  }

  /** Brazilian players grouped by (Brazilian) club: count + average rating. */
  playersByClub(nationality = "Brazil"): Array<{ club: string; clubId: string; count: number; averageOverall: number }> {
    const by = new Map<string, { club: string; players: Player[] }>();
    for (const p of this.searchPlayers({ nationality })) {
      if (!p.club) continue;
      const g = by.get(p.clubId) ?? { club: p.club, players: [] };
      g.players.push(p); by.set(p.clubId, g);
    }
    return [...by.entries()].map(([clubId, g]) => ({
      club: g.club, clubId, count: g.players.length,
      averageOverall: Math.round((g.players.reduce((s, p) => s + (p.overall ?? 0), 0) / g.players.length) * 10) / 10,
    })).sort((a, b) => b.count - a.count || a.club.localeCompare(b.club));
  }

  // ---- Formatting (spec example answer shapes) ----

  formatMatch(m: Match): string {
    const score = m.homeGoals != null && m.awayGoals != null ? `${m.homeGoals}-${m.awayGoals}` : "score unavailable";
    const extra = m.round != null ? ` Round ${m.round}` : m.stage ? ` (${m.stage})` : "";
    return `${m.dateIso ?? "undated"}: ${m.homeTeam} ${score} ${m.awayTeam} (${m.competition}${extra})`;
  }

  formatHeadToHead(a: string, b: string, q: Omit<MatchQuery, "team" | "opponent"> = {}): string {
    const h = this.headToHead(a, b, q);
    const lines = [`${a} vs ${b}:`, ...h.matches.map((m) => `- ${this.formatMatch(m)}`)];
    lines.push("", `Head-to-head in dataset: ${a} ${h.aWins} wins, ${b} ${h.bWins} wins, ${h.draws} draws`);
    return lines.join("\n");
  }

  formatTeamStats(stats: TeamStats): string {
    return [
      `${stats.team} ${stats.venue} record${stats.competition ? ` (${stats.competition}${stats.season ? ` ${stats.season}` : ""})` : ""}:`,
      `- Matches: ${stats.matches}`,
      `- Wins: ${stats.wins}, Draws: ${stats.draws}, Losses: ${stats.losses}`,
      `- Goals For: ${stats.goalsFor}, Goals Against: ${stats.goalsAgainst}`,
      `- Win rate: ${stats.winRate}%`,
    ].join("\n");
  }

  formatStandings(competition: string, season: number, limit?: number): string {
    const rows = this.standings(competition, season, limit);
    const lines = [`${season} ${normalizeCompetition(competition)} Final Standings (calculated from matches):`];
    rows.forEach((r, i) => lines.push(`${r.rank}. ${r.team} - ${r.points} pts (${r.wins}W, ${r.draws}D, ${r.losses}L)${i === 0 ? " - Champion" : ""}`));
    return lines.join("\n");
  }
}
