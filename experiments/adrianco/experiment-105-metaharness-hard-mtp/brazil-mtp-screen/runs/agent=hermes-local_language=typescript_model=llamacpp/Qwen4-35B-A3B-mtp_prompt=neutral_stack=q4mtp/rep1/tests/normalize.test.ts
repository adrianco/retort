/**
 * Normalisation unit tests: team names, dates, numbers, competitions, positions.
 * These cover the "Data Quality Notes" requirements from the specification:
 * team name variations, multiple date formats, and UTF-8/accent handling.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  isDerby,
  normalizeTeam,
  parseDate,
  parseNullableInt,
  parseSeason,
  positionFamily,
  resolveCompetitionFamily,
  teamsMatch,
} from '../src/normalize.ts';

describe('Team name normalisation', () => {
  const key = (name: string): string => normalizeTeam(name).key;

  it('strips state suffixes', () => {
    assert.equal(key('Palmeiras-SP'), 'palmeiras');
    assert.equal(key('Flamengo-RJ'), 'flamengo');
    assert.equal(key('América - MG'), 'america-mineiro');
    assert.equal(key('Vasco da Gama-RJ'), 'vasco');
  });

  it('folds accents', () => {
    assert.equal(key('Grêmio'), 'gremio');
    assert.equal(key('Gremio'), 'gremio');
    assert.equal(key('São Paulo'), 'sao paulo');
    assert.equal(key('Sao Paulo-SP'), 'sao paulo');
    assert.equal(key('Avaí'), 'avai');
    assert.equal(key('Ceará'), 'ceara');
  });

  it('treats spelling variants of the same club as one team', () => {
    // Atlético Mineiro / Atlético-MG / Atletico MG
    assert.equal(key('Atlético-MG'), 'atletico-mineiro');
    assert.equal(key('Atletico Mineiro'), 'atletico-mineiro');
    assert.equal(key('Atlético Mineiro - MG'), 'atletico-mineiro');
    assert.equal(key('America MG'), 'america-mineiro');
    assert.equal(key('América-MG'), 'america-mineiro');
    // Atlético Paranaense / Atlético-PR / Athletico-PR (with and without "h")
    assert.equal(key('Atlético-PR'), 'atletico-paranaense');
    assert.equal(key('Athletico Paranaense - PR'), 'atletico-paranaense');
    assert.equal(key('Atlético Paranaense'), 'atletico-paranaense');
    // Corinthians full name
    assert.equal(key('Sport Club Corinthians Paulista'), 'corinthians');
    assert.equal(key('Corinthians-SP'), 'corinthians');
    // Athletico/Atlético merge
    assert.equal(key('Athletico-PR'), 'atletico-paranaense');
  });

  it('keeps distinct clubs distinct', () => {
    assert.notEqual(key('Atlético-MG'), key('America-MG'));
    assert.notEqual(key('Santos'), key('Santos Laguna'));
    assert.notEqual(key('Nautico'), key('Nautico Capibaribe'));
    assert.notEqual(key('Bragantino'), key('Red Bull Brasil'));
    assert.notEqual(key('Flamengo'), key('Fluminense'));
  });

  it('strips club-type words and annotations', () => {
    assert.equal(key('Ceará Sporting Club'), 'ceara');
    assert.equal(key('Fortaleza EC'), 'fortaleza');
    assert.equal(key('Fortaleza FC'), 'fortaleza');
    assert.equal(key('EC Bahia'), 'bahia');
    assert.equal(key('Vitoria EC'), 'vitoria');
    assert.equal(
      key('Boavista Sport Club (antigo Esporte Clube Barreira) - RJ'),
      'boavista',
    );
    assert.equal(normalizeTeam('Boavista Sport Club (antigo Esporte Clube Barreira) - RJ').state, 'rj');
  });

  it('joins initial-style names', () => {
    assert.equal(key('C. R. B. - AL'), 'crb');
    assert.equal(key('A.s.a. - AL'), 'asa');
  });

  it('handles foreign region codes from Libertadores', () => {
    const uru = normalizeTeam('Nacional (URU)');
    assert.equal(uru.key, 'nacional');
    assert.equal(uru.state, 'uru');
    assert.equal(key('Nacional-URU'), 'nacional');
    assert.equal(key('Barcelona-EQU'), 'barcelona');
    assert.equal(normalizeTeam('Barcelona-EQU').state, 'equ');
  });

  it('soft-matches states in queries', () => {
    const teamRJ = normalizeTeam('Botafogo-RJ');
    const teamNoState = normalizeTeam('Botafogo');
    assert.ok(teamsMatch(teamRJ, normalizeTeam('Botafogo')));
    assert.ok(teamsMatch(teamNoState, normalizeTeam('Botafogo-RJ')));
    assert.ok(teamsMatch(teamRJ, normalizeTeam('Botafogo-RJ')));
    assert.ok(!teamsMatch(teamRJ, normalizeTeam('Botafogo-SP')));
    assert.ok(!teamsMatch(teamRJ, normalizeTeam('Flamengo')));
  });
});

describe('Date parsing', () => {
  it('parses ISO datetimes', () => {
    const r = parseDate('2012-05-19 18:30:00');
    assert.equal(r.date, '2012-05-19');
    assert.equal(r.time, '18:30');
  });

  it('parses plain ISO dates', () => {
    const r = parseDate('2023-09-24');
    assert.equal(r.date, '2023-09-24');
    assert.equal(r.time, null);
  });

  it('parses Brazilian DD/MM/YYYY dates', () => {
    const r = parseDate('29/03/2003');
    assert.equal(r.date, '2003-03-29');
  });

  it('returns null for missing/invalid values', () => {
    assert.equal(parseDate('NA').date, null);
    assert.equal(parseDate('').date, null);
    assert.equal(parseDate('-').date, null);
    assert.equal(parseDate('32/01/2003').date, null);
    assert.equal(parseDate(undefined).date, null);
  });
});

describe('Number and season parsing', () => {
  it('parseNullableInt handles NA, dashes and floats', () => {
    assert.equal(parseNullableInt('NA'), null);
    assert.equal(parseNullableInt('-'), null);
    assert.equal(parseNullableInt(''), null);
    assert.equal(parseNullableInt('1.0'), 1);
    assert.equal(parseNullableInt('3'), 3);
  });

  it('parseSeason handles NA', () => {
    assert.equal(parseSeason('2019'), 2019);
    assert.equal(parseSeason('NA'), null);
    assert.equal(parseSeason(''), null);
  });
});

describe('Competition resolution', () => {
  it('maps common names to families', () => {
    assert.equal(resolveCompetitionFamily('Brasileirão'), 'brasileirao');
    assert.equal(resolveCompetitionFamily('Serie A'), 'brasileirao');
    assert.equal(resolveCompetitionFamily('Copa do Brasil'), 'copa-do-brasil');
    assert.equal(resolveCompetitionFamily('cup'), 'copa-do-brasil');
    assert.equal(resolveCompetitionFamily('Libertadores'), 'libertadores');
    assert.equal(resolveCompetitionFamily('Série B'), 'serie-b');
    assert.equal(resolveCompetitionFamily('all'), 'all');
    assert.equal(resolveCompetitionFamily(undefined), 'all');
  });

  it('returns null for unknown competitions', () => {
    assert.equal(resolveCompetitionFamily('Euroleague'), null);
  });
});

describe('Position families and derbies', () => {
  it('maps positions to families', () => {
    assert.equal(positionFamily('GK'), 'GK');
    assert.equal(positionFamily('CB'), 'DF');
    assert.equal(positionFamily('LWB'), 'DF');
    assert.equal(positionFamily('CM'), 'MF');
    assert.equal(positionFamily('CDM'), 'MF');
    assert.equal(positionFamily('ST'), 'FW');
    assert.equal(positionFamily('LW'), 'FW');
  });

  it('recognises traditional derbies in both orders', () => {
    assert.ok(isDerby('flamengo', 'fluminense').derby);
    assert.ok(isDerby('fluminense', 'flamengo').derby);
    assert.equal(isDerby('flamengo', 'fluminense').name, 'Fla-Flu');
    assert.ok(isDerby('gremio', 'internacional').derby);
    assert.ok(!isDerby('palmeiras', 'santos').derby);
  });
});