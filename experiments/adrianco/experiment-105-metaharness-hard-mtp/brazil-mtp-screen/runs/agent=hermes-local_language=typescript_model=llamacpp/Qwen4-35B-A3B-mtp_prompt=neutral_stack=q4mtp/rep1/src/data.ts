/**
 * Data loading and unification.
 *
 * Reads the six CSVs from data/kaggle/ and turns them into:
 *   - `matches`:   every match row from the five match files (provenance kept)
 *   - `canonical`: the deduplicated "primary source" match set used by the
 *                  query layer (see below)
 *   - `players`:   the FIFA player database
 *
 * Overlap policy: several files cover the same competitions (e.g. the
 * dedicated Brasileirao file and novo_campeonato_brasileiro.csv both cover
 * 2012-2019; BR-Football-Dataset.csv overlaps both plus Copa do Brasil).
 * To avoid double counting, the canonical set picks ONE primary source per
 * (competition family, season):
 *   - Brasileirao: 2012-2022 -> Brasileirao_Matches.csv
 *                  2003-2011 -> novo_campeonato_brasileiro.csv
 *                  2023+     -> BR-Football-Dataset.csv (Serie A)
 *   - Copa do Brasil: 2012-2021 -> Brazilian_Cup_Matches.csv
 *                     other years -> BR-Football-Dataset.csv
 *   - Libertadores / Serie B / Serie C: their only source file.
 * All rows remain available through `matches` (searchable with a `source`
 * filter), so no data is hidden — only de-duplicated for statistics.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseCsvTable, type CsvTable } from './csv.ts';
import {
  foldText,
  normalizeTeam,
  parseDate,
  parseNullableFloat,
  parseNullableInt,
  parseSeason,
  positionFamily,
} from './normalize.ts';
import type {
  CompetitionFamily,
  DataSourceInfo,
  MatchRecord,
  MatchStats,
  PlayerRecord,
  SourceFileId,
} from './types.ts';

/** Where the CSV files live by default (repo root: data/kaggle). */
export function defaultDataDir(): string {
  if (process.env['BRAZILIAN_SOCCER_DATA_DIR']) {
    return resolve(process.env['BRAZILIAN_SOCCER_DATA_DIR']);
  }
  // dist/server.js or src/data.ts -> repo root is two levels up from src/.
  const here = dirname(fileURLToPath(import.meta.url));
  return resolve(here, '..', 'data', 'kaggle');
}

const FILES: Record<SourceFileId, string> = {
  brasileirao: 'Brasileirao_Matches.csv',
  cup: 'Brazilian_Cup_Matches.csv',
  libertadores: 'Libertadores_Matches.csv',
  brfootball: 'BR-Football-Dataset.csv',
  historic: 'novo_campeonato_brasileiro.csv',
};

const FIFA_FILE = 'fifa_data.csv';

/** In-memory store holding all loaded datasets and derived indexes. */
export class DataStore {
  /** Every match row from the five match files. */
  readonly matches: MatchRecord[] = [];
  /** De-duplicated primary-source match set (see module comment). */
  readonly canonical: MatchRecord[] = [];
  /** FIFA player records. */
  readonly players: PlayerRecord[] = [];
  /** Per-file metadata for the data-overview tool. */
  readonly sources: DataSourceInfo[] = [];
  /** Normalised team key -> most common display name. */
  readonly teamDisplay = new Map<string, string>();
  /** Normalised team key -> set of state codes seen. */
  readonly teamStates = new Map<string, Set<string>>();
  /** key -> (display name -> occurrence count), used to pick the most common display. */
  private displayCounts = new Map<string, Map<string, number>>();
  /** team key -> canonical matches involving that team (either side). */
  private byTeamKey = new Map<string, MatchRecord[]>();
  /** Set of team keys that appear in match data (used for cross-file player queries). */
  private matchTeamKeys = new Set<string>();
  /** Team keys seen in Brazilian competitions (Brasileirao/cup/Serie B/C), used
   *  to tell Brazilian clubs apart from foreign Libertadores clubs. */
  private brazilianClubKeys = new Set<string>();
  /** Load time in ms (for the performance notes). */
  loadTimeMs = 0;
  dataDir: string;

  constructor(dataDir?: string) {
    this.dataDir = dataDir ?? defaultDataDir();
    this.load();
  }

  // ---------------------------------------------------------------- loading

  private load(): void {
    const t0 = Date.now();
    this.loadBrasileirao();
    this.loadCup();
    this.loadLibertadores();
    this.loadBrFootball();
    this.loadHistoric();
    this.loadPlayers();
    this.buildCanonical();
    this.buildIndexes();
    this.loadTimeMs = Date.now() - t0;
  }

  private readTable(file: string): CsvTable {
    const path = resolve(this.dataDir, file);
    if (!existsSync(path)) {
      throw new Error(`Missing data file: ${path}`);
    }
    // node:fs read as utf8; parseCsvTable strips any BOM.
    return parseCsvTable(readFileSync(path, 'utf8'));
  }

  private registerTeam(display: string, key: string, state: string | null): void {
    if (key === '') return;
    let counts = this.displayCounts.get(key);
    if (!counts) {
      counts = new Map();
      this.displayCounts.set(key, counts);
    }
    counts.set(display, (counts.get(display) ?? 0) + 1);
    let states = this.teamStates.get(key);
    if (!states) {
      states = new Set();
      this.teamStates.set(key, states);
    }
    if (state) states.add(state);
  }

  private addMatch(m: MatchRecord): void {
    this.matches.push(m);
    this.registerTeam(m.home.display, m.home.key, m.home.state);
    this.registerTeam(m.away.display, m.away.key, m.away.state);
  }

  private loadBrasileirao(): void {
    const { headers, rows } = this.readTable(FILES.brasileirao);
    rows.forEach((r, i) => {
      const { date, time } = parseDate(r['datetime']);
      const home = normalizeTeam(r['home_team'] ?? '');
      const away = normalizeTeam(r['away_team'] ?? '');
      this.addMatch({
        id: `brasileirao:${i + 1}`,
        source: 'brasileirao',
        competition: 'Brasileirao Serie A',
        family: 'brasileirao',
        date,
        time,
        season: parseSeason(r['season']),
        round: r['round'] || null,
        stage: null,
        home,
        away,
        homeGoals: parseNullableInt(r['home_goal']),
        awayGoals: parseNullableInt(r['away_goal']),
        venue: null,
        declaredWinner: null,
        stats: null,
        raw: r,
      });
    });
    this.sources.push({
      id: 'brasileirao',
      file: FILES.brasileirao,
      label: 'Brasileirao Serie A matches (2012-2022)',
      description: 'Brasileirão Série A matches with state suffixes in team names.',
      license: 'CC BY 4.0 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro)',
      rows: rows.length,
      columns: headers,
      seasons: '2012-2022',
      notes: ['82 rows have "NA" goals (result unavailable); excluded from statistics.'],
    });
  }

  private loadCup(): void {
    const { headers, rows } = this.readTable(FILES.cup);
    rows.forEach((r, i) => {
      const { date, time } = parseDate(r['datetime']);
      this.addMatch({
        id: `cup:${i + 1}`,
        source: 'cup',
        competition: 'Copa do Brasil',
        family: 'copa-do-brasil',
        date,
        time,
        season: parseSeason(r['season']),
        round: r['round'] || null,
        stage: null,
        home: normalizeTeam(r['home_team'] ?? ''),
        away: normalizeTeam(r['away_team'] ?? ''),
        homeGoals: parseNullableInt(r['home_goal']),
        awayGoals: parseNullableInt(r['away_goal']),
        venue: null,
        declaredWinner: null,
        stats: null,
        raw: r,
      });
    });
    this.sources.push({
      id: 'cup',
      file: FILES.cup,
      label: 'Copa do Brasil matches (2012-2021)',
      description: 'Copa do Brasil matches; team names carry " - UF" suffixes and long forms.',
      license: 'CC BY 4.0 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro)',
      rows: rows.length,
      columns: headers,
      seasons: '2012-2021',
      notes: ['16 rows have "NA" goals (result unavailable).'],
    });
  }

  private loadLibertadores(): void {
    const { headers, rows } = this.readTable(FILES.libertadores);
    rows.forEach((r, i) => {
      const { date, time } = parseDate(r['datetime']);
      this.addMatch({
        id: `libertadores:${i + 1}`,
        source: 'libertadores',
        competition: 'Copa Libertadores',
        family: 'libertadores',
        date,
        time,
        season: parseSeason(r['season']),
        round: null,
        stage: r['stage'] || null,
        home: normalizeTeam(r['home_team'] ?? ''),
        away: normalizeTeam(r['away_team'] ?? ''),
        homeGoals: parseNullableInt(r['home_goal']),
        awayGoals: parseNullableInt(r['away_goal']),
        venue: null,
        declaredWinner: null,
        stats: null,
        raw: r,
      });
    });
    this.sources.push({
      id: 'libertadores',
      file: FILES.libertadores,
      label: 'Copa Libertadores matches (2013-2022)',
      description: 'Copa Libertadores matches including non-Brazilian clubs; stages from group stage to final.',
      license: 'CC BY 4.0 (Kaggle: ricardomattos05/jogos-do-campeonato-brasileiro)',
      rows: rows.length,
      columns: headers,
      seasons: '2013-2022 (some rows "NA")',
      notes: ['2 rows have "-" goals (result unavailable).', 'Includes clubs from other South American countries.'],
    });
  }

  private loadBrFootball(): void {
    const { headers, rows } = this.readTable(FILES.brfootball);
    const familyByTournament: Record<string, CompetitionFamily> = {
      'serie a': 'brasileirao',
      'serie b': 'serie-b',
      'serie c': 'serie-c',
      'copa do brasil': 'copa-do-brasil',
    };
    const competitionByTournament: Record<string, string> = {
      'serie a': 'Brasileirao Serie A',
      'serie b': 'Série B',
      'serie c': 'Série C',
      'copa do brasil': 'Copa do Brasil',
    };
    rows.forEach((r, i) => {
      const tournament = foldText(r['tournament'] ?? '');
      const family = familyByTournament[tournament];
      if (!family) return; // unknown tournament -> skip
      const { date } = parseDate(r['date']);
      const time = (r['time'] ?? '').trim() || null;
      const season = date ? Number(date.slice(0, 4)) : null;
      const stats: MatchStats = {
        homeCorner: parseNullableFloat(r['home_corner']) ?? undefined,
        awayCorner: parseNullableFloat(r['away_corner']) ?? undefined,
        homeAttack: parseNullableFloat(r['home_attack']) ?? undefined,
        awayAttack: parseNullableFloat(r['away_attack']) ?? undefined,
        homeShots: parseNullableFloat(r['home_shots']) ?? undefined,
        awayShots: parseNullableFloat(r['away_shots']) ?? undefined,
        totalCorners: parseNullableFloat(r['total_corners']) ?? undefined,
        htResult: r['ht_result'] || undefined,
        atResult: r['at_result'] || undefined,
      };
      this.addMatch({
        id: `brfootball:${i + 1}`,
        source: 'brfootball',
        competition: competitionByTournament[tournament] ?? (r['tournament'] ?? tournament),
        family,
        date,
        time,
        season,
        round: null,
        stage: null,
        home: normalizeTeam(r['home'] ?? ''),
        away: normalizeTeam(r['away'] ?? ''),
        homeGoals: parseNullableInt(r['home_goal']),
        awayGoals: parseNullableInt(r['away_goal']),
        venue: null,
        declaredWinner: null,
        stats,
        raw: r,
      });
    });
    this.sources.push({
      id: 'brfootball',
      file: FILES.brfootball,
      label: 'Extended match statistics (2014-2023)',
      description: 'Serie A/B/C and Copa do Brasil matches with corners, attacks and shots.',
      license: 'CC0 Public Domain (Kaggle: cuecacuela/brazilian-football-matches)',
      rows: rows.length,
      columns: headers,
      seasons: '2014-2023',
      notes: ['Overlaps the dedicated Brasileirao/Copa files for 2014-2021; excluded from the canonical set there.'],
    });
  }

  private loadHistoric(): void {
    const { headers, rows } = this.readTable(FILES.historic);
    rows.forEach((r, i) => {
      const { date } = parseDate(r['Data']);
      this.addMatch({
        id: `historic:${i + 1}`,
        source: 'historic',
        competition: 'Brasileirao (historical)',
        family: 'brasileirao',
        date,
        time: null,
        season: parseSeason(r['Ano']),
        round: r['Rodada'] || null,
        stage: null,
        home: normalizeTeam(r['Equipe_mandante'] ?? ''),
        away: normalizeTeam(r['Equipe_visitante'] ?? ''),
        homeGoals: parseNullableInt(r['Gols_mandante']),
        awayGoals: parseNullableInt(r['Gols_visitante']),
        venue: r['Arena'] || null,
        declaredWinner: r['Vencedor'] || null,
        stats: null,
        raw: r,
      });
    });
    this.sources.push({
      id: 'historic',
      file: FILES.historic,
      label: 'Historical Brasileirao (2003-2019)',
      description: 'Campeonato Brasileiro matches 2003-2019 with Brazilian date format (DD/MM/YYYY), stadium and declared winner.',
      license: 'CC BY 4.0 (Kaggle: macedojleo/campeonato-brasileiro-2003-a-2019)',
      rows: rows.length,
      columns: headers,
      seasons: '2003-2019',
      notes: ['2003-2005 include more than 20 clubs (pre-format changes); standings for those years mix divisions.'],
    });
  }

  private loadPlayers(): void {
    const path = resolve(this.dataDir, FIFA_FILE);
    if (!existsSync(path)) {
      throw new Error(`Missing data file: ${path}`);
    }
    const { headers, rows } = parseCsvTable(readFileSync(path, 'utf8'));
    const skillColumns = headers.filter((h) =>
      ['Crossing', 'Finishing', 'HeadingAccuracy', 'ShortPassing', 'Volleys', 'Dribbling',
        'Curve', 'FKAccuracy', 'LongPassing', 'BallControl', 'Acceleration', 'SprintSpeed',
        'Agility', 'Reactions', 'Balance', 'ShotPower', 'Jumping', 'Stamina', 'Strength',
        'LongShots', 'Aggression', 'Interceptions', 'Positioning', 'Vision', 'Penalties'].includes(h),
    );
    const positionColumns = headers.filter((h) =>
      ['LS', 'ST', 'RS', 'LW', 'LF', 'CF', 'RF', 'RW', 'LAM', 'CAM', 'RAM', 'LM', 'LCM',
        'CM', 'RCM', 'RM', 'LWB', 'LDM', 'CDM', 'RDM', 'RWB', 'LB', 'LCB', 'CB', 'RCB', 'RB'].includes(h),
    );

    rows.forEach((r, i) => {
      const name = (r['Name'] ?? '').trim();
      if (name === '') return;
      const club = (r['Club'] ?? '').trim();
      const clubRef = normalizeTeam(club);
      const skills: Record<string, number> = {};
      for (const col of skillColumns) {
        const v = parseNullableInt(r[col]);
        if (v !== null) skills[col] = v;
      }
      const positionRatings: Record<string, number> = {};
      for (const col of positionColumns) {
        // Values look like "88+2" (base rating + bonus).
        const m = /^(\d+)/.exec((r[col] ?? '').trim());
        if (m) positionRatings[col] = Number(m[1]);
      }
      this.players.push({
        id: r['ID'] || String(i + 1),
        name,
        nameKey: foldText(name),
        age: parseNullableInt(r['Age']),
        nationality: (r['Nationality'] ?? '').trim(),
        overall: parseNullableInt(r['Overall']) ?? 0,
        potential: parseNullableInt(r['Potential']) ?? 0,
        club,
        clubKey: clubRef.key,
        position: (r['Position'] ?? '').trim(),
        positionFamily: positionFamily(r['Position'] ?? ''),
        jerseyNumber: (r['Jersey Number'] ?? '').trim(),
        height: (r['Height'] ?? '').trim(),
        weight: (r['Weight'] ?? '').trim(),
        value: (r['Value'] ?? '').trim(),
        wage: (r['Wage'] ?? '').trim(),
        preferredFoot: (r['Preferred Foot'] ?? '').trim(),
        joined: (r['Joined'] ?? '').trim(),
        contractUntil: (r['Contract Valid Until'] ?? '').trim(),
        skills,
        positionRatings,
        raw: r,
      });
    });

    this.sources.push({
      id: 'fifa',
      file: FIFA_FILE,
      label: 'FIFA player database (18,207 players)',
      description: 'Player ratings, attributes, clubs and nationalities (FIFA-style database).',
      license: 'Apache 2.0 (Kaggle: youssefelbadry10/fifa-players-data)',
      rows: rows.length,
      columns: headers,
      seasons: 'n/a (player snapshots)',
      notes: [
        'Only 8 Brazilian clubs appear (20 players each): Bahia, Botafogo, Chapecoense, Ceará, Cruzeiro, Fluminense, Internacional, Santos.',
        'Clubs like Flamengo/Palmeiras/Corinthians are NOT in this extract; queries for them return an explicit "not in dataset" response.',
      ],
    });
  }

  // -------------------------------------------------------------- canonical

  /** Decide the primary source for a (family, season) pair. */
  private primarySource(family: CompetitionFamily, season: number | null): SourceFileId | null {
    if (season === null) {
      // Season-less rows: use the family's dedicated file when it exists.
      if (family === 'libertadores') return 'libertadores';
      return null;
    }
    switch (family) {
      case 'brasileirao':
        if (season >= 2012 && season <= 2022) return 'brasileirao';
        if (season >= 2003 && season <= 2011) return 'historic';
        return 'brfootball';
      case 'copa-do-brasil':
        if (season >= 2012 && season <= 2021) return 'cup';
        return 'brfootball';
      case 'libertadores':
        return 'libertadores';
      case 'serie-b':
      case 'serie-c':
        return 'brfootball';
    }
  }

  private buildCanonical(): void {
    const seen = new Set<string>();
    for (const m of this.matches) {
      const primary = this.primarySource(m.family, m.season);
      if (primary !== m.source) continue;
      // De-duplicate identical rows within the same source (same date+teams).
      const dupKey = `${m.date}|${m.home.key}|${m.away.key}|${m.homeGoals}|${m.awayGoals}`;
      if (seen.has(dupKey)) continue;
      seen.add(dupKey);
      this.canonical.push(m);
    }
    this.canonical.sort(compareMatchesChronological);
  }

  private buildIndexes(): void {
    for (const m of this.canonical) {
      for (const key of [m.home.key, m.away.key]) {
        if (key === '') continue;
        let list = this.byTeamKey.get(key);
        if (!list) {
          list = [];
          this.byTeamKey.set(key, list);
        }
        list.push(m);
        this.matchTeamKeys.add(key);
      }
    }
    // Also index team keys from the full match set (for "known teams" checks).
    for (const m of this.matches) {
      this.matchTeamKeys.add(m.home.key);
      this.matchTeamKeys.add(m.away.key);
    }
    // Brazilian clubs = teams seen in Brazilian competitions (anything except
    // the Libertadores file, which contains foreign clubs).
    for (const m of this.canonical) {
      if (m.family === 'libertadores') continue;
      this.brazilianClubKeys.add(m.home.key);
      this.brazilianClubKeys.add(m.away.key);
    }
    // Pick the most frequently used display name per team key.
    for (const [key, counts] of this.displayCounts) {
      let best = key;
      let bestCount = -1;
      for (const [display, count] of counts) {
        if (count > bestCount || (count === bestCount && display < best)) {
          best = display;
          bestCount = count;
        }
      }
      this.teamDisplay.set(key, best);
    }
  }

  // ----------------------------------------------------------------- access

  /** Canonical matches involving a team key (index-backed). */
  matchesForTeamKey(key: string): MatchRecord[] {
    return this.byTeamKey.get(key) ?? [];
  }

  /** True when the key belongs to a club seen in match data. */
  isKnownMatchTeam(key: string): boolean {
    return this.matchTeamKeys.has(key);
  }

  /** True when the key belongs to a club that played in Brazilian competitions. */
  isBrazilianClub(key: string): boolean {
    return this.brazilianClubKeys.has(key);
  }

  /** Display name most commonly used for a team key. */
  displayForTeamKey(key: string): string {
    return this.teamDisplay.get(key) ?? key;
  }

  /** Distinct seasons present in the canonical set for a family. */
  seasonsForFamily(family: CompetitionFamily): number[] {
    const set = new Set<number>();
    for (const m of this.canonical) {
      if (m.family === family && m.season !== null) set.add(m.season);
    }
    return [...set].sort((a, b) => a - b);
  }
}

function compareMatchesChronological(a: MatchRecord, b: MatchRecord): number {
  const ad = a.date ?? '';
  const bd = b.date ?? '';
  if (ad !== bd) return ad < bd ? -1 : 1;
  return a.id < b.id ? -1 : 1;
}