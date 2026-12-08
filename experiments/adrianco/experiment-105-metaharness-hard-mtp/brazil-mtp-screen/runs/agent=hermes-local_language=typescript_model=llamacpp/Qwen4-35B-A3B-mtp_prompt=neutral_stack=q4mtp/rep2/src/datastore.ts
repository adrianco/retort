/**
 * DataStore: loads the six Kaggle CSVs, unifies them into a single
 * match/player knowledge graph, and builds query indexes.
 *
 * De-duplication & merging
 * ------------------------
 * The same Brasileirão fixture can appear in up to three files (a dedicated
 * file, a historical file, and the extended-stats file). Records are merged
 * on (competition, season, date, normalized home, normalized away) with a
 * per-competition source priority; later sources only fill fields the primary
 * source lacks (round, stadium, corner/shot stats, missing scores recorded as
 * "NA" elsewhere, etc.).
 *
 * Season inference
 * ----------------
 * BR-Football-Dataset.csv has no season column. League seasons here run
 * within one calendar year, EXCEPT the pandemic-affected 2020 season
 * (Aug 2020 - Feb/Mar 2021). League matches dated Jan-Apr 2021 are therefore
 * attributed to season 2020; everything else uses the calendar year. Copa do
 * Brasil matches always use the calendar year (the cup is played in-year).
 *
 * Data-quality handling
 * --------------------
 *  - Goal values "NA"/"-"/"" become null and are excluded from aggregates
 *    (but merges can recover them from another source).
 *  - One Libertadores row (Flamengo vs Athletico "final") has no date/season
 *    at all; it is kept with nulls and simply never matches date filters.
 *  - FIFA free agents have an empty Club; their club key is "".
 */

import { existsSync } from 'node:fs';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { parseCsvTable } from './csv.js';
import {
  displayTeamName,
  foldText,
  normalizeTeamName,
  normalizeTime,
  parseIntOrNull,
  parseFloatOrNull,
  parseDate,
  parseSeason,
} from './normalize.js';
import type {
  CompetitionId,
  DatasetInfo,
  MatchRecord,
  MatchStats,
  PlayerRecord,
  PositionGroup,
} from './types.js';

/** Display names per competition. */
export const COMPETITION_NAMES: Record<CompetitionId, string> = {
  'brasileirao-serie-a': 'Brasileirão Série A',
  'brasileirao-serie-b': 'Brasileirão Série B',
  'brasileirao-serie-c': 'Brasileirão Série C',
  'copa-do-brasil': 'Copa do Brasil',
  'copa-libertadores': 'Copa Libertadores',
};

/** Map BR-Football tournament labels to competition ids. */
const BR_TOURNAMENT_MAP: Record<string, CompetitionId> = {
  'Serie A': 'brasileirao-serie-a',
  'Serie B': 'brasileirao-serie-b',
  'Serie C': 'brasileirao-serie-c',
  'Copa do Brasil': 'copa-do-brasil',
};

/** FIFA position code -> broad group. */
const POSITION_GROUPS: Record<string, PositionGroup> = {
  GK: 'Goalkeeper',
  LB: 'Defender', 'RB': 'Defender', 'CB': 'Defender', 'LCB': 'Defender', 'RCB': 'Defender',
  'LWB': 'Defender', 'RWB': 'Defender', 'SW': 'Defender',
  LM: 'Midfielder', 'RM': 'Midfielder', 'CM': 'Midfielder', 'LCM': 'Midfielder',
  'RCM': 'Midfielder', 'CDM': 'Midfielder', 'CAM': 'Midfielder', 'LAM': 'Midfielder',
  'RAM': 'Midfielder', 'DM': 'Midfielder', 'MFC': 'Midfielder',
  LS: 'Forward', 'ST': 'Forward', 'RS': 'Forward', 'LW': 'Forward', 'RW': 'Forward',
  'CF': 'Forward', 'LF': 'Forward', 'RF': 'Forward',
};

export function positionGroup(position: string): PositionGroup {
  return POSITION_GROUPS[position.trim().toUpperCase()] ?? 'Unknown';
}

/** Everything the query layer needs, built once at startup. */
export interface DataStore {
  /** De-duplicated, merged matches. */
  matches: MatchRecord[];
  players: PlayerRecord[];
  /** Raw row counts per source file (pre-dedup). */
  fileRowCounts: Record<string, number>;
  /** Matches indexed by canonical team key (appears as home or away). */
  matchesByTeam: Map<string, MatchRecord[]>;
  matchesBySeason: Map<number, MatchRecord[]>;
  matchesByCompetition: Map<CompetitionId, MatchRecord[]>;
  playersByNationality: Map<string, PlayerRecord[]>;
  playersByClub: Map<string, PlayerRecord[]>;
  /** Canonical team key -> preferred display name (most frequent raw spelling). */
  teamDisplayNames: Map<string, string>;
  /** Canonical keys of clubs that appear in Brazilian domestic competitions. */
  brazilianClubKeys: Set<string>;
  /** Number of merged-away duplicate rows. */
  duplicateCount: number;
  /** Load duration in ms. */
  loadTimeMs: number;
  dataDir: string;
}

interface RawMatch {
  rec: MatchRecord;
  priority: number; // lower = more authoritative
}

/** Resolve the default data directory (repo-root data/kaggle). */
export function defaultDataDir(): string {
  if (process.env.BRAZILIAN_SOCCER_DATA_DIR) return resolve(process.env.BRAZILIAN_SOCCER_DATA_DIR);
  // Works from src/ (tsx) and dist/src/ (compiled): walk up until data/kaggle is found.
  let dir = import.meta.dirname;
  for (let i = 0; i < 5; i += 1) {
    const candidate = join(dir, 'data', 'kaggle');
    if (existsSync(candidate)) return candidate;
    const parent = dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return resolve(import.meta.dirname, '..', '..', 'data', 'kaggle');
}

function readTable(dataDir: string, file: string) {
  return parseCsvTable(readFileSync(join(dataDir, file), 'utf-8'));
}

/** Infer season for BR-Football rows (no season column). */
function inferBrSeason(dateIso: string | null, competitionId: CompetitionId): number | null {
  if (!dateIso) return null;
  const year = Number(dateIso.slice(0, 4));
  const month = Number(dateIso.slice(5, 7));
  if (competitionId !== 'copa-do-brasil' && year === 2021 && month <= 4) {
    return 2020; // pandemic-affected 2020 season ran into early 2021
  }
  return year;
}

function deriveWinner(home: number | null, away: number | null): 'home' | 'away' | 'draw' | null {
  if (home === null || away === null) return null;
  if (home > away) return 'home';
  if (away > home) return 'away';
  return 'draw';
}

/** Fill null fields of `target` from `src` (merge secondary sources). */
function mergeMatch(target: MatchRecord, src: MatchRecord): void {
  target.sources.push(...src.sources.filter((s) => !target.sources.includes(s)));
  if (target.homeGoals === null && src.homeGoals !== null) target.homeGoals = src.homeGoals;
  if (target.awayGoals === null && src.awayGoals !== null) target.awayGoals = src.awayGoals;
  if (target.round === null && src.round !== null) target.round = src.round;
  if (target.stage === null && src.stage !== null) target.stage = src.stage;
  if (target.stadium === null && src.stadium !== null) target.stadium = src.stadium;
  if (target.time === null && src.time !== null) target.time = src.time;
  if (target.homeState === null && src.homeState !== null) target.homeState = src.homeState;
  if (target.awayState === null && src.awayState !== null) target.awayState = src.awayState;
  if (!target.stats && src.stats) target.stats = src.stats;
  target.winner = deriveWinner(target.homeGoals, target.awayGoals) ?? target.winner;
}

function loadBrasileirao(dataDir: string): RawMatch[] {
  const { rows } = readTable(dataDir, 'Brasileirao_Matches.csv');
  return rows.map((r, i) => {
    const { date, time } = parseDate(r.datetime);
    const home = normalizeTeamName(r.home_team);
    const away = normalizeTeamName(r.away_team);
    const hg = parseIntOrNull(r.home_goal);
    const ag = parseIntOrNull(r.away_goal);
    const rec: MatchRecord = {
      id: `bras-${i}`,
      sources: ['Brasileirao_Matches.csv'],
      competitionId: 'brasileirao-serie-a',
      competition: COMPETITION_NAMES['brasileirao-serie-a'],
      season: parseSeason(r.season),
      date,
      time,
      round: r.round?.trim() || null,
      stage: null,
      homeTeam: r.home_team,
      awayTeam: r.away_team,
      homeTeamKey: home.key,
      awayTeamKey: away.key,
      homeState: r.home_team_state?.trim() || home.state,
      awayState: r.away_team_state?.trim() || away.state,
      homeGoals: hg,
      awayGoals: ag,
      stadium: null,
      winner: deriveWinner(hg, ag),
      stats: null,
    };
    return { rec, priority: 0 };
  });
}

function loadCup(dataDir: string): RawMatch[] {
  const { rows } = readTable(dataDir, 'Brazilian_Cup_Matches.csv');
  return rows.map((r, i) => {
    const { date, time } = parseDate(r.datetime);
    const home = normalizeTeamName(r.home_team);
    const away = normalizeTeamName(r.away_team);
    const hg = parseIntOrNull(r.home_goal);
    const ag = parseIntOrNull(r.away_goal);
    const rec: MatchRecord = {
      id: `cup-${i}`,
      sources: ['Brazilian_Cup_Matches.csv'],
      competitionId: 'copa-do-brasil',
      competition: COMPETITION_NAMES['copa-do-brasil'],
      season: parseSeason(r.season),
      date,
      time,
      round: r.round?.trim() || null,
      stage: null,
      homeTeam: r.home_team,
      awayTeam: r.away_team,
      homeTeamKey: home.key,
      awayTeamKey: away.key,
      homeState: home.state,
      awayState: away.state,
      homeGoals: hg,
      awayGoals: ag,
      stadium: null,
      winner: deriveWinner(hg, ag),
      stats: null,
    };
    return { rec, priority: 0 };
  });
}

function loadLibertadores(dataDir: string): RawMatch[] {
  const { rows } = readTable(dataDir, 'Libertadores_Matches.csv');
  return rows.map((r, i) => {
    const { date, time } = parseDate(r.datetime);
    const home = normalizeTeamName(r.home_team);
    const away = normalizeTeamName(r.away_team);
    const hg = parseIntOrNull(r.home_goal);
    const ag = parseIntOrNull(r.away_goal);
    const rec: MatchRecord = {
      id: `lib-${i}`,
      sources: ['Libertadores_Matches.csv'],
      competitionId: 'copa-libertadores',
      competition: COMPETITION_NAMES['copa-libertadores'],
      season: parseSeason(r.season),
      date,
      time,
      round: null,
      stage: r.stage?.trim() || null,
      homeTeam: r.home_team,
      awayTeam: r.away_team,
      homeTeamKey: home.key,
      awayTeamKey: away.key,
      homeState: null,
      awayState: null,
      homeGoals: hg,
      awayGoals: ag,
      stadium: null,
      winner: deriveWinner(hg, ag),
      stats: null,
    };
    return { rec, priority: 0 };
  });
}

function loadBrFootball(dataDir: string): RawMatch[] {
  const { rows } = readTable(dataDir, 'BR-Football-Dataset.csv');
  const out: RawMatch[] = [];
  rows.forEach((r, i) => {
    const competitionId = BR_TOURNAMENT_MAP[r.tournament?.trim()];
    if (!competitionId) return; // unknown tournament label: skip
    const { date } = parseDate(r.date);
    const home = normalizeTeamName(r.home);
    const away = normalizeTeamName(r.away);
    const hg = parseIntOrNull(r.home_goal);
    const ag = parseIntOrNull(r.away_goal);
    const stats: MatchStats = {
      homeCorner: parseFloatOrNull(r.home_corner),
      awayCorner: parseFloatOrNull(r.away_corner),
      homeAttack: parseFloatOrNull(r.home_attack),
      awayAttack: parseFloatOrNull(r.away_attack),
      homeShots: parseFloatOrNull(r.home_shots),
      awayShots: parseFloatOrNull(r.away_shots),
      totalCorners: parseFloatOrNull(r.total_corners),
      htResult: (['WON', 'DRAW', 'LOST'] as const).includes(r.ht_result?.trim() as 'WON')
        ? (r.ht_result.trim() as 'WON' | 'DRAW' | 'LOST')
        : null,
      atResult: (['WON', 'DRAW', 'LOST'] as const).includes(r.at_result?.trim() as 'WON')
        ? (r.at_result.trim() as 'WON' | 'DRAW' | 'LOST')
        : null,
    };
    const rec: MatchRecord = {
      id: `brf-${i}`,
      sources: ['BR-Football-Dataset.csv'],
      competitionId,
      competition: COMPETITION_NAMES[competitionId],
      season: inferBrSeason(date, competitionId),
      date,
      time: normalizeTime(r.time),
      round: null,
      stage: null,
      homeTeam: r.home,
      awayTeam: r.away,
      homeTeamKey: home.key,
      awayTeamKey: away.key,
      homeState: home.state,
      awayState: away.state,
      homeGoals: hg,
      awayGoals: ag,
      stadium: null,
      winner: deriveWinner(hg, ag),
      stats,
    };
    out.push({ rec, priority: competitionId === 'copa-do-brasil' ? 1 : 2 });
  });
  return out;
}

function loadHistorico(dataDir: string): RawMatch[] {
  const { rows } = readTable(dataDir, 'novo_campeonato_brasileiro.csv');
  return rows.map((r, i) => {
    const { date } = parseDate(r.Data);
    const home = normalizeTeamName(r.Equipe_mandante);
    const away = normalizeTeamName(r.Equipe_visitante);
    const hg = parseIntOrNull(r.Gols_mandante);
    const ag = parseIntOrNull(r.Gols_visitante);
    const vencedor = r.Vencedor?.trim();
    const rec: MatchRecord = {
      id: `nov-${i}`,
      sources: ['novo_campeonato_brasileiro.csv'],
      competitionId: 'brasileirao-serie-a',
      competition: COMPETITION_NAMES['brasileirao-serie-a'],
      season: parseSeason(r.Ano),
      date,
      time: null,
      round: r.Rodada?.trim() || null,
      stage: null,
      homeTeam: r.Equipe_mandante,
      awayTeam: r.Equipe_visitante,
      homeTeamKey: home.key,
      awayTeamKey: away.key,
      homeState: r.Mandante_UF?.trim() || home.state,
      awayState: r.Visitante_UF?.trim() || away.state,
      homeGoals: hg,
      awayGoals: ag,
      stadium: r.Arena?.trim() || null,
      winner:
        deriveWinner(hg, ag) ??
        (vencedor === 'Mandante' ? 'home' : vencedor === 'Visitante' ? 'away' : vencedor === 'Empate' ? 'draw' : null),
      stats: null,
    };
    return { rec, priority: 1 };
  });
}

function loadPlayers(dataDir: string): PlayerRecord[] {
  const { rows } = readTable(dataDir, 'fifa_data.csv');
  const num = (v: string | undefined): number | null => {
    const n = parseIntOrNull(v);
    return n;
  };
  return rows.map((r, i) => {
    const clubRaw = (r.Club ?? '').trim();
    const club = normalizeTeamName(clubRaw);
    const skills = {
      crossing: num(r.Crossing),
      finishing: num(r.Finishing),
      headingAccuracy: num(r.HeadingAccuracy),
      shortPassing: num(r.ShortPassing),
      volleys: num(r.Volleys),
      dribbling: num(r.Dribbling),
      curve: num(r.Curve),
      freeKickAccuracy: num(r.FKAccuracy),
      longPassing: num(r.LongPassing),
      ballControl: num(r.BallControl),
      acceleration: num(r.Acceleration),
      sprintSpeed: num(r.SprintSpeed),
      agility: num(r.Agility),
      reactions: num(r.Reactions),
      balance: num(r.Balance),
      shotPower: num(r.ShotPower),
      jumping: num(r.Jumping),
      stamina: num(r.Stamina),
      strength: num(r.Strength),
      longShots: num(r.LongShots),
      aggression: num(r.Aggression),
      interceptions: num(r.Interceptions),
      positioning: num(r.Positioning),
      vision: num(r.Vision),
      penalties: num(r.Penalties),
      composure: num(r.Composure),
    };
    const hasSkills = Object.values(skills).some((v) => v !== null);
    return {
      id: r.ID?.trim() || `fifa-${i}`,
      name: (r.Name ?? '').trim(),
      age: num(r.Age),
      nationality: (r.Nationality ?? '').trim(),
      overall: num(r.Overall),
      potential: num(r.Potential),
      club: clubRaw,
      clubKey: club.key,
      position: (r.Position ?? '').trim(),
      positionGroup: positionGroup(r.Position ?? ''),
      jerseyNumber: (r['Jersey Number'] ?? '').trim() || null,
      height: (r.Height ?? '').trim() || null,
      weight: (r.Weight ?? '').trim() || null,
      preferredFoot: (r['Preferred Foot'] ?? '').trim() || null,
      skills: hasSkills ? skills : null,
    };
  });
}

/** De-duplicate + merge raw matches across sources (two passes). */
function dedupeMatches(raw: RawMatch[]): { matches: MatchRecord[]; duplicateCount: number } {
  let duplicateCount = 0;
  // Process in priority order so the most authoritative record is the primary.
  const sorted = [...raw].sort((a, b) => a.priority - b.priority);

  // Pass 1: exact key (competition|season|date|home|away).
  const byKey = new Map<string, RawMatch>();
  for (const rm of sorted) {
    const key = exactKey(rm.rec);
    const existing = byKey.get(key);
    if (existing) {
      duplicateCount += 1;
      mergeMatch(existing.rec, rm.rec);
    } else {
      byKey.set(key, rm);
    }
  }

  // Pass 2: fuzzy pass for date-shifted duplicates. BR-Football-Dataset.csv
  // records some kick-off dates one day off from the other sources (timezone
  // artifact), so also merge records sharing competition+season+team-pair with
  // dates within 2 days. Two legs of the same fixture are never that close,
  // so this cannot merge distinct matches.
  const byPair = new Map<string, RawMatch[]>();
  for (const rm of byKey.values()) {
    const { rec } = rm;
    if (!rec.date || rec.season === null) continue;
    const pairKey = `${rec.competitionId}|${rec.season}|${[rec.homeTeamKey, rec.awayTeamKey].sort().join('|')}`;
    let list = byPair.get(pairKey);
    if (!list) {
      list = [];
      byPair.set(pairKey, list);
    }
    list.push(rm);
  }
  const consumed = new Set<RawMatch>();
  for (const list of byPair.values()) {
    if (list.length < 2) continue;
    list.sort((a, b) => (a.rec.date as string).localeCompare(b.rec.date as string));
    for (let i = 0; i < list.length; i += 1) {
      if (consumed.has(list[i] as RawMatch)) continue;
      for (let j = i + 1; j < list.length; j += 1) {
        if (consumed.has(list[j] as RawMatch)) continue;
        const a = list[i] as RawMatch;
        const b = list[j] as RawMatch;
        const days = Math.abs(dayDiff(a.rec.date as string, b.rec.date as string));
        if (days > 2) break; // list is date-sorted; later pairs are further apart
        duplicateCount += 1;
        // Fold the lower-priority record into the higher-priority one.
        const [target, src] = a.priority <= b.priority ? [a, b] : [b, a];
        mergeMatch(target.rec, src.rec);
        consumed.add(src);
      }
    }
  }

  const matches = [...byKey.values()]
    .filter((rm) => !consumed.has(rm))
    .map((rm) => rm.rec);
  return { matches, duplicateCount };
}

function exactKey(rec: MatchRecord): string {
  const seasonKey = rec.season !== null ? String(rec.season) : 'x';
  const dateKey = rec.date ?? 'nodate';
  return `${rec.competitionId}|${seasonKey}|${dateKey}|${rec.homeTeamKey}|${rec.awayTeamKey}`;
}

/** Absolute difference in days between two ISO dates. */
function dayDiff(a: string, b: string): number {
  const ta = Date.parse(`${a}T00:00:00Z`);
  const tb = Date.parse(`${b}T00:00:00Z`);
  return Math.round(Math.abs(ta - tb) / 86400000);
}

/** Build preferred display names from the most frequent raw spelling per key. */
function buildTeamDisplayNames(matches: MatchRecord[]): Map<string, string> {
  const counts = new Map<string, Map<string, number>>();
  for (const m of matches) {
    for (const [raw, key] of [[m.homeTeam, m.homeTeamKey], [m.awayTeam, m.awayTeamKey]] as const) {
      if (!key) continue;
      let inner = counts.get(key);
      if (!inner) {
        inner = new Map();
        counts.set(key, inner);
      }
      inner.set(raw.trim(), (inner.get(raw.trim()) ?? 0) + 1);
    }
  }
  const out = new Map<string, string>();
  for (const [key, inner] of counts) {
    let best = '';
    let bestCount = -1;
    for (const [raw, c] of inner) {
      // Prefer the most frequent spelling; ties -> shorter (cleaner) name.
      if (c > bestCount || (c === bestCount && raw.length < best.length)) {
        best = raw;
        bestCount = c;
      }
    }
    out.set(key, best || displayTeamName(key));
  }
  return out;
}

/**
 * Load and unify all datasets. Throws if a file is missing or unreadable.
 */
export function loadDataStore(dataDir?: string): DataStore {
  const dir = dataDir ? resolve(dataDir) : defaultDataDir();
  const t0 = Date.now();

  const raw: RawMatch[] = [
    ...loadBrasileirao(dir),
    ...loadCup(dir),
    ...loadLibertadores(dir),
    ...loadBrFootball(dir),
    ...loadHistorico(dir),
  ];
  const fileRowCounts: Record<string, number> = {
    'Brasileirao_Matches.csv': raw.filter((r) => r.rec.sources[0] === 'Brasileirao_Matches.csv').length,
    'Brazilian_Cup_Matches.csv': raw.filter((r) => r.rec.sources[0] === 'Brazilian_Cup_Matches.csv').length,
    'Libertadores_Matches.csv': raw.filter((r) => r.rec.sources[0] === 'Libertadores_Matches.csv').length,
    'BR-Football-Dataset.csv': raw.filter((r) => r.rec.sources[0] === 'BR-Football-Dataset.csv').length,
    'novo_campeonato_brasileiro.csv': raw.filter((r) => r.rec.sources[0] === 'novo_campeonato_brasileiro.csv').length,
  };

  const { matches, duplicateCount } = dedupeMatches(raw);
  const players = loadPlayers(dir);
  fileRowCounts['fifa_data.csv'] = players.length;

  // Indexes.
  const matchesByTeam = new Map<string, MatchRecord[]>();
  const matchesBySeason = new Map<number, MatchRecord[]>();
  const matchesByCompetition = new Map<CompetitionId, MatchRecord[]>();
  for (const m of matches) {
    for (const key of [m.homeTeamKey, m.awayTeamKey]) {
      if (!key) continue;
      let list = matchesByTeam.get(key);
      if (!list) {
        list = [];
        matchesByTeam.set(key, list);
      }
      list.push(m);
    }
    if (m.season !== null) {
      let list = matchesBySeason.get(m.season);
      if (!list) {
        list = [];
        matchesBySeason.set(m.season, list);
      }
      list.push(m);
    }
    let list = matchesByCompetition.get(m.competitionId);
    if (!list) {
      list = [];
      matchesByCompetition.set(m.competitionId, list);
    }
    list.push(m);
  }

  const playersByNationality = new Map<string, PlayerRecord[]>();
  const playersByClub = new Map<string, PlayerRecord[]>();
  for (const p of players) {
    const nat = foldText(p.nationality);
    let list = playersByNationality.get(nat);
    if (!list) {
      list = [];
      playersByNationality.set(nat, list);
    }
    list.push(p);
    if (p.clubKey) {
      list = playersByClub.get(p.clubKey);
      if (!list) {
        list = [];
        playersByClub.set(p.clubKey, list);
      }
      list.push(p);
    }
  }

  const teamDisplayNames = buildTeamDisplayNames(matches);
  const brazilianClubKeys = new Set<string>();
  for (const [compId, list] of matchesByCompetition) {
    if (compId === 'copa-libertadores') continue; // contains foreign clubs
    for (const m of list) {
      if (m.homeTeamKey) brazilianClubKeys.add(m.homeTeamKey);
      if (m.awayTeamKey) brazilianClubKeys.add(m.awayTeamKey);
    }
  }

  return {
    matches,
    players,
    fileRowCounts,
    matchesByTeam,
    matchesBySeason,
    matchesByCompetition,
    playersByNationality,
    playersByClub,
    teamDisplayNames,
    brazilianClubKeys,
    duplicateCount,
    loadTimeMs: Date.now() - t0,
    dataDir: dir,
  };
}

/** Overview of the loaded datasets (for the get_dataset_info tool). */
export function datasetInfo(store: DataStore): DatasetInfo {
  const seasonRange = (list: MatchRecord[]): string => {
    const seasons = [...new Set(list.map((m) => m.season).filter((s): s is number => s !== null))].sort((a, b) => a - b);
    if (seasons.length === 0) return 'n/a';
    return seasons.length === 1 ? String(seasons[0]) : `${seasons[0]}-${seasons[seasons.length - 1]}`;
  };
  const dateRange = (list: MatchRecord[]): string => {
    const dates = list.map((m) => m.date).filter((d): d is string => d !== null).sort();
    if (dates.length === 0) return 'n/a';
    return `${dates[0]} to ${dates[dates.length - 1]}`;
  };
  const files: DatasetInfo['files'] = [];
  const fileCompetition: Array<[string, CompetitionId]> = [
    ['Brasileirao_Matches.csv', 'brasileirao-serie-a'],
    ['Brazilian_Cup_Matches.csv', 'copa-do-brasil'],
    ['Libertadores_Matches.csv', 'copa-libertadores'],
    ['BR-Football-Dataset.csv', 'brasileirao-serie-a'],
    ['novo_campeonato_brasileiro.csv', 'brasileirao-serie-a'],
  ];
  for (const [file, compId] of fileCompetition) {
    const rows = store.matches.filter((m) => m.sources[0] === file);
    files.push({
      file,
      competition: COMPETITION_NAMES[compId],
      rows: store.fileRowCounts[file] ?? rows.length,
      seasonRange: seasonRange(rows),
      dateRange: dateRange(rows),
    });
  }
  files.push({
    file: 'fifa_data.csv',
    competition: 'Player database (FIFA)',
    rows: store.fileRowCounts['fifa_data.csv'] ?? store.players.length,
    seasonRange: 'FIFA 2019 snapshot',
    dateRange: 'n/a',
  });

  return {
    files,
    totals: {
      matches: store.matches.length,
      uniqueTeams: store.matchesByTeam.size,
      players: store.players.length,
      competitions: store.matchesByCompetition.size,
    },
    notes: [
      `Matches overlapping across source files were de-duplicated and merged (${store.duplicateCount} duplicate rows folded in).`,
      'Matches with "NA" scores are kept but excluded from win/draw/loss and standings calculations.',
      'Team names are normalized across files (state suffixes, accents, full club names).',
      'BR-Football league matches dated Jan-Apr 2021 are attributed to the 2020 season (pandemic-affected calendar).',
    ],
  };
}