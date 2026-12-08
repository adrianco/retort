/**
 * Datastore tests: loading all six CSVs, cross-file de-duplication/merging,
 * season inference and data-quality handling (spec: "Data Quality Notes" +
 * "Success Criteria: All 6 CSV files are loadable and queryable").
 */

import { beforeAll, describe, expect, it } from 'vitest';
import { datasetInfo, loadDataStore, type DataStore } from '../src/datastore.js';
import type { CompetitionId } from '../src/types.js';

let store: DataStore;

beforeAll(() => {
  store = loadDataStore();
}, 30_000);

describe('Feature: Dataset loading', () => {
  it('Scenario: all six CSV files load with expected row counts', () => {
    expect(store.fileRowCounts).toEqual({
      'Brasileirao_Matches.csv': 4180,
      'Brazilian_Cup_Matches.csv': 1337,
      'Libertadores_Matches.csv': 1255,
      'BR-Football-Dataset.csv': 10296,
      'novo_campeonato_brasileiro.csv': 6886,
      'fifa_data.csv': 18207,
    });
  });

  it('Scenario: loading completes well within the 5s aggregate budget', () => {
    expect(store.loadTimeMs).toBeLessThan(5000);
  });

  it('Scenario: every competition in the spec is present', () => {
    const ids: CompetitionId[] = ['brasileirao-serie-a', 'brasileirao-serie-b', 'brasileirao-serie-c', 'copa-do-brasil', 'copa-libertadores'];
    for (const id of ids) {
      expect(store.matchesByCompetition.has(id), id).toBe(true);
    }
  });

  it('Scenario: dataset info reports consistent totals', () => {
    const info = datasetInfo(store);
    expect(info.files).toHaveLength(6);
    expect(info.totals.matches).toBe(store.matches.length);
    expect(info.totals.players).toBe(store.players.length);
    expect(info.notes.length).toBeGreaterThan(0);
  });
});

describe('Feature: Cross-file de-duplication', () => {
  it('Scenario: a full Brasileirão season has exactly 380 matches', () => {
    for (const season of [2015, 2019, 2020, 2021]) {
      const matches = store.matchesByCompetition.get('brasileirao-serie-a')!.filter((m) => m.season === season);
      expect(matches.length, `season ${season}`).toBe(380);
    }
  });

  it('Scenario: 2019 is a perfect double round-robin (190 fixtures, each twice)', () => {
    const matches = store.matchesByCompetition.get('brasileirao-serie-a')!.filter((m) => m.season === 2019);
    const pairs = new Map<string, number>();
    for (const m of matches) {
      const key = [m.homeTeamKey, m.awayTeamKey].sort().join('|');
      pairs.set(key, (pairs.get(key) ?? 0) + 1);
    }
    expect(pairs.size).toBe(190);
    for (const count of pairs.values()) {
      expect(count).toBe(2);
    }
  });

  it('Scenario: the same fixture recorded in several files becomes one merged record', () => {
    const m = store.matches.find(
      (x) => x.date === '2019-04-27' && x.homeTeamKey === 'flamengo' && x.awayTeamKey === 'cruzeiro',
    );
    expect(m).toBeDefined();
    expect(m!.sources.length).toBeGreaterThanOrEqual(2);
    expect(m!.sources).toContain('Brasileirao_Matches.csv');
    expect(m!.homeGoals).toBe(3);
    expect(m!.awayGoals).toBe(1);
    // Merged fields from the historical file survive.
    expect(m!.stadium).toBeTruthy();
    expect(m!.round).toBe('1');
  });

  it('Scenario: BR-Football match statistics survive the merge', () => {
    const withStats = store.matches.filter((m) => m.stats !== null && m.stats.homeCorner !== null);
    expect(withStats.length).toBeGreaterThan(1000);
    const m = withStats[0]!;
    expect(m.stats!.totalCorners === null || typeof m.stats!.totalCorners === 'number').toBe(true);
  });

  it('Scenario: date-shifted duplicates (BR-Football timezone artifact) are merged', () => {
    // Avai vs Atlético-MG, 2019-09-23 in bras/novo but 2019-09-24 in BR-Football.
    const matches = store.matchesByCompetition
      .get('brasileirao-serie-a')!
      .filter((m) => m.season === 2019 && ((m.homeTeamKey === 'avai' && m.awayTeamKey === 'atletico-mg') || (m.homeTeamKey === 'atletico-mg' && m.awayTeamKey === 'avai')));
    expect(matches.length).toBe(2); // two legs, not three records
  });
});

describe('Feature: Data quality handling', () => {
  it('Scenario: pandemic-season league matches in Jan-Apr 2021 count as the 2020 season', () => {
    const season2020 = store.matchesByCompetition.get('brasileirao-serie-a')!.filter((m) => m.season === 2020);
    const earlyDates = season2020.filter((m) => m.date !== null && m.date >= '2021-01-01' && m.date <= '2021-04-30');
    expect(earlyDates.length).toBeGreaterThan(50);
  });

  it('Scenario: NA goals become null and are backfilled from other files when possible', () => {
    // Chapecoense vs Atlético-MG 2016-12-11 has NA goals in Brasileirao_Matches.csv
    // but 0-0 in novo_campeonato_brasileiro.csv.
    const m = store.matches.find(
      (x) => x.date === '2016-12-11' && ((x.homeTeamKey === 'chapecoense' && x.awayTeamKey === 'atletico-mg') || (x.homeTeamKey === 'atletico-mg' && x.awayTeamKey === 'chapecoense')),
    );
    expect(m).toBeDefined();
    expect(m!.homeGoals).not.toBeNull();
    expect(m!.awayGoals).not.toBeNull();
    // A handful of matches remain with unknown scores — they must be null, not 0.
    const nullGoal = store.matches.filter((x) => x.homeGoals === null || x.awayGoals === null);
    expect(nullGoal.length).toBeGreaterThan(0);
    expect(nullGoal.length).toBeLessThan(100);
  });

  it('Scenario: the historical dataset supplies stadium names', () => {
    const withStadium = store.matches.filter((m) => m.stadium !== null && m.stadium.length > 0);
    expect(withStadium.length).toBeGreaterThan(1000);
    expect(withStadium.some((m) => m.stadium === 'Maracanã')).toBe(true);
  });
});

describe('Feature: Player data loading', () => {
  it('Scenario: the FIFA dataset loads with key players intact', () => {
    expect(store.players.length).toBe(18207);
    const neymar = store.players.find((p) => p.name === 'Neymar Jr');
    expect(neymar).toBeDefined();
    expect(neymar!.overall).toBe(92);
    expect(neymar!.nationality).toBe('Brazil');
    expect(store.playersByNationality.get('brazil')?.length).toBe(827);
  });

  it('Scenario: Brazilian club names normalize to match-data keys', () => {
    expect(store.playersByClub.get('gremio')?.length).toBe(20);
    expect(store.playersByClub.get('america-mg')?.length).toBe(20); // "América FC (Minas Gerais)"
    expect(store.brazilianClubKeys.has('gremio')).toBe(true);
    expect(store.brazilianClubKeys.has('paris saint germain')).toBe(false);
  });
});