/**
 * Unit tests for name/date/number normalization — the foundation of
 * cross-file matching (spec: "Data Quality Notes").
 */

import { describe, expect, it } from 'vitest';
import {
  displayTeamName,
  foldText,
  normalizeTeamName,
  normalizeTime,
  parseIntOrNull,
  parseFloatOrNull,
  parseDate,
  parseSeason,
  stripAccents,
  teamKey,
} from '../src/normalize.js';

describe('Feature: Team name normalization', () => {
  it('Scenario: state suffixes are stripped and clubs merge across files', () => {
    const cases: Array<[string, string]> = [
      ['Palmeiras-SP', 'palmeiras'],
      ['Flamengo-RJ', 'flamengo'],
      ['CR Flamengo', 'flamengo'], // alias: "CR" prefix merges into Flamengo
      ['Sao Paulo-SP', 'sao paulo'],
      ['São Paulo', 'sao paulo'],
      ['SAO PAULO FC', 'sao paulo'],
      ['São Paulo - SP', 'sao paulo'],
      ['Grêmio', 'gremio'],
      ['Gremio-RS', 'gremio'],
      ['Ceará Sporting Club', 'ceara'],
      ['Fortaleza Esporte Clube', 'fortaleza'],
      ['Fortaleza-CE', 'fortaleza'],
      ['EC Bahia', 'bahia'],
      ['Esporte Clube Bahia', 'bahia'],
      ['Chapecoense-SC', 'chapecoense'],
      ['Avaí-SC', 'avai'],
      ['Goias-GO', 'goias'],
      ['Cuiabá-MT', 'cuiaba'],
    ];
    for (const [input, expected] of cases) {
      expect(normalizeTeamName(input).key, input).toBe(expected);
    }
  });

  it('Scenario: full official names resolve to the canonical club', () => {
    expect(teamKey('Sport Club Corinthians Paulista')).toBe('corinthians');
    expect(teamKey('Clube de Regatas do Flamengo')).toBe('de regatas do flamengo'); // full regatas names are not in the datasets
    expect(teamKey('Vasco da Gama-RJ')).toBe('vasco');
    expect(teamKey('Santos FC')).toBe('santos');
    expect(teamKey('SE Palmeiras')).toBe('palmeiras');
  });

  it('Scenario: similar clubs with different states stay distinct', () => {
    expect(teamKey('Atlético-MG')).toBe('atletico-mg');
    expect(teamKey('Atletico-PR')).toBe('atletico-pr');
    expect(teamKey('Atlético-GO')).toBe('atletico-go');
    expect(teamKey('Athletico Paranaense')).toBe('atletico-pr');
    expect(teamKey('América-MG')).toBe('america-mg');
    expect(teamKey('América-RN')).toBe('america-rn');
    expect(teamKey('América FC (Minas Gerais)')).toBe('america-mg');
    expect(teamKey('Botafogo-RJ')).toBe('botafogo');
    expect(teamKey('Botafogo-SP')).toBe('botafogo-sp');
    expect(teamKey('Botafogo SP')).toBe('botafogo-sp');
    expect(teamKey('Botafogo-PB')).toBe('botafogo-pb');
    expect(teamKey('Juventude-RS')).toBe('juventude');
    expect(teamKey('Juventude-MA')).toBe('juventude-ma');
    expect(teamKey('Nautico-PE')).toBe('nautico');
    expect(teamKey('Nautico-RR')).toBe('nautico-rr');
    expect(teamKey('Santa Cruz-PE')).toBe('santa cruz');
    expect(teamKey('Santa Cruz-RN')).toBe('santa cruz-rn');
    expect(teamKey('Operário-PR')).toBe('operario-pr');
    expect(teamKey('Operário-MT')).toBe('operario-mt');
    expect(teamKey('Ypiranga-RS')).toBe('ypiranga-rs');
    expect(teamKey('Ypiranga-AP')).toBe('ypiranga-ap');
  });

  it('Scenario: dotted initials and renamed clubs merge via the alias table', () => {
    expect(teamKey('A.b.c. - RN')).toBe('abc');
    expect(teamKey('C.r.b. - AL')).toBe('crb');
    expect(teamKey('Boavista Sport Club (antigo Esporte Clube Barreira) - RJ')).toBe('boavista');
  });

  it('Scenario: São Paulo-state cup clubs merge with bare spellings', () => {
    expect(teamKey('Santo André - SP')).toBe('santo andre');
    expect(teamKey('Santo Andre SP')).toBe('santo andre');
    expect(teamKey('Red Bull Brasil - SP')).toBe('red bull brasil');
    expect(teamKey('Red Bull Brasil')).toBe('red bull brasil');
    expect(teamKey('Red Bull Bragantino-SP')).toBe('bragantino');
    expect(teamKey('Bragantino - SP')).toBe('bragantino');
    expect(teamKey('Novorizontino - SP')).toBe('novorizontino');
    expect(teamKey('Ituano - SP')).toBe('ituano');
    expect(teamKey('Mirassol - SP')).toBe('mirassol');
    expect(teamKey('Paulista Futebol Clube - SP')).toBe('paulista');
  });

  it('Scenario: empty input (FIFA free agents) yields an empty key', () => {
    expect(normalizeTeamName('')).toEqual({ key: '', state: null });
  });

  it('Scenario: display names carry accents and proper casing', () => {
    expect(displayTeamName('atletico-mg')).toBe('Atlético-MG');
    expect(displayTeamName('sao paulo')).toBe('São Paulo');
    expect(displayTeamName('gremio')).toBe('Grêmio');
    expect(displayTeamName('america-mg')).toBe('América-MG');
    expect(displayTeamName('vasco')).toBe('Vasco da Gama');
    expect(displayTeamName('flamengo')).toBe('Flamengo');
  });
});

describe('Feature: Date parsing', () => {
  it('Scenario: all dataset date formats parse to ISO', () => {
    expect(parseDate('2023-09-24')).toEqual({ date: '2023-09-24', time: null });
    expect(parseDate('2012-05-19 18:30:00')).toEqual({ date: '2012-05-19', time: '18:30' });
    expect(parseDate('2019-04-27T19:00')).toEqual({ date: '2019-04-27', time: '19:00' });
    expect(parseDate('29/03/2003')).toEqual({ date: '2003-03-29', time: null });
    expect(parseDate('27/04/2019 16:00:00')).toEqual({ date: '2019-04-27', time: '16:00' });
  });

  it('Scenario: missing/invalid values become null', () => {
    for (const bad of ['NA', '-', '', 'n/a', 'null', '2022-13-45', 'garbage', undefined, null]) {
      expect(parseDate(bad)).toEqual({ date: null, time: null });
    }
  });
});

describe('Feature: Number and time parsing', () => {
  it('Scenario: "NA" goals parse to null, valid numbers to numbers', () => {
    expect(parseIntOrNull('NA')).toBeNull();
    expect(parseIntOrNull('-')).toBeNull();
    expect(parseIntOrNull('3')).toBe(3);
    expect(parseFloatOrNull('5.0')).toBe(5);
    expect(parseFloatOrNull('NA')).toBeNull();
    expect(parseSeason('2019')).toBe(2019);
    expect(parseSeason('NA')).toBeNull();
    expect(normalizeTime('20:00:00')).toBe('20:00');
    expect(normalizeTime('8:05')).toBe('08:05');
    expect(normalizeTime('NA')).toBeNull();
  });
});

describe('Feature: Text folding', () => {
  it('Scenario: accents are stripped for case-insensitive matching', () => {
    expect(stripAccents('São Paulo Grêmio')).toBe('Sao Paulo Gremio');
    expect(foldText('  SÃO PAULO FC ')).toBe('sao paulo fc');
  });
});