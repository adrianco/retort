/**
 * DataStore: loads the six Kaggle CSV datasets and normalizes them into the
 * unified Match / Player models.
 *
 * Design notes
 * ------------
 * - Every raw record is kept (no lossy merging): `store.matches` holds one
 *   entry per CSV row, tagged with its `source` file.
 * - Overlapping competitions (three sources cover Brasileirão) contain
 *   partially distinct fixture sets, so league aggregates pick ONE coherent
 *   source via `resolveBestSource`; `dedupeMatches` merges exact duplicate
 *   fixtures (same competition, season, date, teams AND score — the sources
 *   agree on scores wherever fixtures overlap) for cross-source views.
 * - Player clubs are run through the same team registry as match teams, so
 *   "Santos" never matches "Santos Laguna" and "Atlético Mineiro" matches
 *   both "Atlético Mineiro" and "Atletico-MG" spellings.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseCsvRecords } from './csv.js';
import { positionGroup, resolveTeam, toNumber } from './normalize.js';
import { SOURCE_PRIORITY } from './registry.js';
import type {
  CompetitionId,
  DatasetInfo,
  Match,
  Player,
  TeamRef,
} from './types.js';

const DATA_DIR_FALLBACK = join(dirname(fileURLToPath(import.meta.url)), '..', 'data', 'kaggle');

export const DATASET_FILES = [
  'Brasileirao_Matches.csv',
  'Brazilian_Cup_Matches.csv',
  'Libertadores_Matches.csv',
  'BR-Football-Dataset.csv',
  'novo_campeonato_brasileiro.csv',
  'fifa_data.csv',
] as const;

export type DatasetFile = (typeof DATASET_FILES)[number];

const DATASET_META: Record<
  DatasetFile,
  { description: string; license: string; source: string }
> = {
  'Brasileirao_Matches.csv': {
    description: 'Brasileirão Série A matches (complete 380-match seasons)',
    license: 'CC BY 4.0',
    source:
      'https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro',
  },
  'Brazilian_Cup_Matches.csv': {
    description: 'Copa do Brasil matches, rounds 1-8 (round 8 = final, two legs)',
    license: 'CC BY 4.0',
    source:
      'https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro',
  },
  'Libertadores_Matches.csv': {
    description: 'Copa Libertadores matches with tournament stage',
    license: 'CC BY 4.0',
    source:
      'https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro',
  },
  'BR-Football-Dataset.csv': {
    description:
      'Extended match statistics (Série A/B/C, Copa do Brasil) with corners, attacks and shots',
    license: 'CC0 Public Domain',
    source: 'https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches',
  },
  'novo_campeonato_brasileiro.csv': {
    description: 'Historical Brasileirão 2003-2019 with stadiums and winner column',
    license: 'CC BY 4.0',
    source:
      'https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019',
  },
  'fifa_data.csv': {
    description: 'FIFA player database (ratings, positions, clubs, nationalities)',
    license: 'Apache 2.0',
    source: 'https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data',
  },
};

const TOURNAMENT_TO_COMPETITION: Record<string, CompetitionId> = {
  'serie a': 'brasileirao',
  'brasileirao': 'brasileirao',
  'copa do brasil': 'copa_do_brasil',
  'copa libertadores': 'copa_libertadores',
  'serie b': 'serie_b',
  'serie c': 'serie_c',
};

export class DataStore {
  readonly matches: Match[] = [];
  readonly players: Player[] = [];
  readonly datasets: DatasetInfo[] = [];
  readonly dataDir: string;

  constructor(dataDir?: string) {
    this.dataDir = dataDir ?? resolve(process.cwd(), 'data', 'kaggle');
  }

  private readRecords(file: DatasetFile): Record<string, string>[] {
    const path = join(this.dataDir, file);
    const text = readFileSync(path, 'utf8'); // Node decodes UTF-8; BOM handled in csv.ts
    return parseCsvRecords(text);
  }

  /** Load all datasets. Throws if a file is missing. */
  load(): this {
    this.loadBrasileirao();
    this.loadCup();
    this.loadLibertadores();
    this.loadBrFootball();
    this.loadHistoric();
    this.loadPlayers();
    return this;
  }

  private pushMatch(match: Match, file: DatasetFile): void {
    this.matches.push(match);
    let info = this.datasets.find((d) => d.file === file);
    if (!info) {
      info = {
        file,
        ...DATASET_META[file],
        rows: 0,
        columns: [],
        seasons: [],
        competitions: [],
      };
      this.datasets.push(info);
    }
    info.rows += 1;
    if (match.season && !info.seasons.includes(match.season)) info.seasons.push(match.season);
    if (!info.competitions.includes(match.competition)) info.competitions.push(match.competition);
  }

  private finishDataset(file: DatasetFile, columns: string[]): void {
    const info = this.datasets.find((d) => d.file === file);
    if (info) {
      info.columns = columns;
      info.seasons.sort();
    }
  }

  private makeMatch(
    file: DatasetFile,
    rowIndex: number,
    competition: CompetitionId,
    homeRaw: string,
    awayRaw: string,
    homeGoals: number,
    awayGoals: number,
    opts: {
      season?: string | null;
      date?: string | null;
      dateTime?: string | null;
      round?: string | null;
      stage?: string | null;
      stadium?: string | null;
      homeStateHint?: string | null;
      awayStateHint?: string | null;
      stats?: Match['stats'];
      raw: Record<string, string>;
    },
  ): Match {
    const home: TeamRef = resolveTeam(homeRaw, opts.homeStateHint);
    const away: TeamRef = resolveTeam(awayRaw, opts.awayStateHint);
    const winner: Match['winner'] =
      homeGoals > awayGoals ? 'home' : awayGoals > homeGoals ? 'away' : 'draw';
    return {
      id: `${file}#${rowIndex}`,
      competition,
      source: file,
      season: opts.season ?? null,
      date: opts.date ?? null,
      dateTime: opts.dateTime ?? null,
      round: opts.round ?? null,
      stage: opts.stage ?? null,
      home,
      away,
      homeGoals,
      awayGoals,
      winner,
      stadium: opts.stadium ?? null,
      stats: opts.stats,
      raw: opts.raw,
    };
  }

  private loadBrasileirao(): void {
    const file: DatasetFile = 'Brasileirao_Matches.csv';
    const records = this.readRecords(file);
    records.forEach((r, i) => {
      const { date, dateTime } = splitDateTime(r.datetime);
      this.pushMatch(
        this.makeMatch(file, i, 'brasileirao', r.home_team ?? '', r.away_team ?? '',
          toNumber(r.home_goal) ?? 0, toNumber(r.away_goal) ?? 0, {
            season: r.season || null,
            date,
            dateTime,
            round: r.round || null,
            homeStateHint: r.home_team_state,
            awayStateHint: r.away_team_state,
            raw: r,
          }),
        file,
      );
    });
    this.finishDataset(file, Object.keys(records[0] ?? {}));
  }

  private loadCup(): void {
    const file: DatasetFile = 'Brazilian_Cup_Matches.csv';
    const records = this.readRecords(file);
    records.forEach((r, i) => {
      const { date, dateTime } = splitDateTime(r.datetime);
      this.pushMatch(
        this.makeMatch(file, i, 'copa_do_brasil', r.home_team ?? '', r.away_team ?? '',
          toNumber(r.home_goal) ?? 0, toNumber(r.away_goal) ?? 0, {
            season: r.season || null,
            date,
            dateTime,
            round: r.round || null,
            raw: r,
          }),
        file,
      );
    });
    this.finishDataset(file, Object.keys(records[0] ?? {}));
  }

  private loadLibertadores(): void {
    const file: DatasetFile = 'Libertadores_Matches.csv';
    const records = this.readRecords(file);
    records.forEach((r, i) => {
      const { date, dateTime } = splitDateTime(r.datetime);
      const seasonRaw = (r.season ?? '').trim();
      this.pushMatch(
        this.makeMatch(file, i, 'copa_libertadores', r.home_team ?? '', r.away_team ?? '',
          toNumber(r.home_goal) ?? 0, toNumber(r.away_goal) ?? 0, {
            season: seasonRaw && seasonRaw.toUpperCase() !== 'NA' ? seasonRaw : null,
            date,
            dateTime,
            stage: r.stage || null,
            raw: r,
          }),
        file,
      );
    });
    this.finishDataset(file, Object.keys(records[0] ?? {}));
  }

  private loadBrFootball(): void {
    const file: DatasetFile = 'BR-Football-Dataset.csv';
    const records = this.readRecords(file);
    records.forEach((r, i) => {
      const competition =
        TOURNAMENT_TO_COMPETITION[(r.tournament ?? '').trim().toLowerCase()] ?? null;
      if (!competition) return; // unknown tournament: skip rather than mislabel
      const date = (r.date ?? '').trim() || null;
      const time = (r.time ?? '').trim();
      const dateTime = date && time ? `${date}T${time.length === 5 ? `${time}:00` : time}` : null;
      const season = date && date.length >= 4 ? date.slice(0, 4) : null;
      const num = (v: string | undefined): number | undefined => {
        const n = toNumber(v);
        return n === null ? undefined : Math.round(n);
      };
      const stats = {
        homeCorners: num(r.home_corner),
        awayCorners: num(r.away_corner),
        totalCorners: num(r.total_corners),
        homeAttacks: num(r.home_attack),
        awayAttacks: num(r.away_attack),
        homeShots: num(r.home_shots),
        awayShots: num(r.away_shots),
        halftimeResult: r.ht_result || undefined,
        fulltimeResult: r.at_result || undefined,
      };
      this.pushMatch(
        this.makeMatch(file, i, competition, r.home ?? '', r.away ?? '',
          toNumber(r.home_goal) ?? 0, toNumber(r.away_goal) ?? 0, {
            season,
            date,
            dateTime,
            stats,
            raw: r,
          }),
        file,
      );
    });
    this.finishDataset(file, Object.keys(records[0] ?? {}));
  }

  private loadHistoric(): void {
    const file: DatasetFile = 'novo_campeonato_brasileiro.csv';
    const records = this.readRecords(file);
    records.forEach((r, i) => {
      const brDate = (r.Data ?? '').trim();
      const iso = parseBrazilianDate(brDate);
      this.pushMatch(
        this.makeMatch(file, i, 'brasileirao',
          r.Equipe_mandante ?? '', r.Equipe_visitante ?? '',
          toNumber(r.Gols_mandante) ?? 0, toNumber(r.Gols_visitante) ?? 0, {
            season: (r.Ano ?? '').trim() || null,
            date: iso,
            round: (r.Rodada ?? '').trim() || null,
            stadium: (r.Arena ?? '').trim() || null,
            homeStateHint: (r.Mandante_UF ?? '').trim() || null,
            awayStateHint: (r.Visitante_UF ?? '').trim() || null,
            raw: r,
          }),
        file,
      );
    });
    this.finishDataset(file, Object.keys(records[0] ?? {}));
  }

  private loadPlayers(): void {
    const file: DatasetFile = 'fifa_data.csv';
    const records = this.readRecords(file);
    for (const r of records) {
      const name = (r.Name ?? '').trim();
      if (!name) continue;
      const club = (r.Club ?? '').trim();
      const clubRef = resolveTeam(club);
      this.players.push({
        id: (r.ID ?? '').trim(),
        name,
        nameKey: foldForSearch(name),
        age: toNumber(r.Age),
        nationality: (r.Nationality ?? '').trim(),
        overall: toNumber(r.Overall),
        potential: toNumber(r.Potential),
        club,
        clubKey: clubRef.key,
        clubCanonical: clubRef.canonical,
        position: (r.Position ?? '').trim(),
        positionGroup: positionGroup(r.Position ?? ''),
        jerseyNumber: (r['Jersey Number'] ?? '').trim() || null,
        height: (r.Height ?? '').trim() || null,
        weight: (r.Weight ?? '').trim() || null,
        preferredFoot: (r['Preferred Foot'] ?? '').trim() || null,
        value: (r.Value ?? '').trim() || null,
        wage: (r.Wage ?? '').trim() || null,
        internationalReputation: toNumber(r['International Reputation']),
        skillMoves: toNumber(r['Skill Moves']),
        weakFoot: toNumber(r['Weak Foot']),
        raw: r,
      });
    }
    // Players are not matches, so register the dataset entry explicitly.
    this.datasets.push({
      file,
      description: DATASET_META[file].description,
      license: DATASET_META[file].license,
      source: DATASET_META[file].source,
      rows: this.players.length,
      columns: Object.keys(records[0] ?? {}),
      seasons: [],
      competitions: [],
    });
  }
}

function splitDateTime(raw: string | undefined): { date: string | null; dateTime: string | null } {
  if (!raw) return { date: null, dateTime: null };
  const text = raw.trim();
  const m = text.match(/^(\d{4}-\d{2}-\d{2})[T ](\d{2}:\d{2})(?::(\d{2}))?/);
  if (m) {
    const ss = m[3] ? (m[3] as string) : '00';
    return { date: m[1] as string, dateTime: `${m[1]}T${m[2]}:${ss}` };
  }
  const d = text.match(/^(\d{4}-\d{2}-\d{2})/);
  return { date: d ? (d[1] as string) : null, dateTime: null };
}

function parseBrazilianDate(raw: string): string | null {
  const m = raw.match(/^(\d{2})\/(\d{2})\/(\d{4})$/);
  if (!m) return null;
  return `${m[3]}-${m[2]}-${m[1]}`;
}

function foldForSearch(value: string): string {
  return value
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

/**
 * Merge duplicate fixtures. Two records are duplicates when they share
 * competition, season, both team identity keys AND the scoreline — the date
 * is deliberately NOT part of the key because the same fixture is recorded
 * with differing kickoff dates/times across sources (and the sources agree
 * on scores wherever fixtures overlap: zero mismatches on 2019 overlap).
 * Within one source this key is unique per fixture: a double round-robin
 * meets twice with swapped venues, and cup ties are two legs with swapped
 * venues, so distinct fixtures never collide.
 */
export function dedupeMatches(matches: Match[]): Match[] {
  const byKey = new Map<string, Match>();
  for (const m of matches) {
    const key = [
      m.competition,
      m.season ?? '',
      m.home.key,
      m.away.key,
      m.homeGoals,
      m.awayGoals,
    ].join('|');
    const existing = byKey.get(key);
    if (!existing) {
      byKey.set(key, m);
      continue;
    }
    // Keep the richer record, merging provenance.
    const merged: Match = {
      ...existing,
      stats: existing.stats ?? m.stats,
      stage: existing.stage ?? m.stage,
      round: existing.round ?? m.round,
      stadium: existing.stadium ?? m.stadium,
      dateTime: existing.dateTime ?? m.dateTime,
    };
    byKey.set(key, merged);
  }
  return [...byKey.values()];
}

/**
 * Pick the single best source for a competition/season slice: the source
 * contributing the most records, ties broken by the curated priority list.
 * League aggregates use this so a season is never assembled from mismatched
 * partial datasets.
 */
export function resolveBestSource(
  matches: Match[],
  competition?: string | null,
  season?: string | null,
): string | null {
  const counts = new Map<string, number>();
  for (const m of matches) {
    if (competition && m.competition !== competition) continue;
    if (season && m.season !== season) continue;
    counts.set(m.source, (counts.get(m.source) ?? 0) + 1);
  }
  if (counts.size === 0) return null;
  const priority = competition ? (SOURCE_PRIORITY[competition] ?? []) : [];
  let best: string | null = null;
  let bestCount = -1;
  let bestPriority = Number.POSITIVE_INFINITY;
  for (const [source, count] of counts) {
    const idx = priority.indexOf(source);
    const prio = idx === -1 ? priority.length : idx;
    if (count > bestCount || (count === bestCount && prio < bestPriority)) {
      best = source;
      bestCount = count;
      bestPriority = prio;
    }
  }
  return best;
}

/** Load the store from `data/kaggle` (or an explicit directory). */
export function loadDataStore(dataDir?: string): DataStore {
  const dir = dataDir ?? (existsSync(join(process.cwd(), 'data', 'kaggle'))
    ? join(process.cwd(), 'data', 'kaggle')
    : DATA_DIR_FALLBACK);
  return new DataStore(dir).load();
}
