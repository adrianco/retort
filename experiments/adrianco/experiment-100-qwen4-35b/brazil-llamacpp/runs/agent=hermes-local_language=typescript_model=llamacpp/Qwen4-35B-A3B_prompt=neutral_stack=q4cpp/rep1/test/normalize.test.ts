/**
 * Feature: name & date normalization
 *
 * Covers the data-quality requirements from the specification:
 *  - team name variations (state suffixes, accents, full names)
 *  - distinct clubs sharing base names must NOT be merged
 *  - multiple date formats (ISO, ISO+time, Brazilian DD/MM/YYYY)
 *  - UTF-8 / accent handling
 */

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  cleanCore,
  extractState,
  foldAccents,
  parseDate,
  parseDateTime,
  positionGroup,
  resolveTeam,
  teamMatchesQuery,
  toNumber,
} from '../src/normalize.js';

test('Scenario: fold accents', () => {
  assert.equal(foldAccents('São Paulo'), 'Sao Paulo');
  assert.equal(foldAccents('Grêmio'), 'Gremio');
  assert.equal(foldAccents('Avaí'), 'Avai');
  assert.equal(foldAccents('Fortaleza Esporte Clube'), 'Fortaleza Esporte Clube');
});

test('Scenario: state suffix extraction requires a separator', () => {
  assert.deepEqual(extractState('Palmeiras-SP'), { core: 'Palmeiras', state: 'SP' });
  assert.deepEqual(extractState('Palmeiras - SP'), { core: 'Palmeiras', state: 'SP' });
  assert.deepEqual(extractState('Santos AP'), { core: 'Santos', state: 'AP' });
  assert.deepEqual(extractState('Botafogo RJ'), { core: 'Botafogo', state: 'RJ' });
  // No false positives on words that merely end in two letters:
  assert.deepEqual(extractState('Internacional'), { core: 'Internacional', state: null });
  assert.deepEqual(extractState('Atletico Mineiro'), { core: 'Atletico Mineiro', state: null });
  assert.deepEqual(extractState('Flamengo'), { core: 'Flamengo', state: null });
  // Non-UF two-letter tokens are not states:
  assert.deepEqual(extractState('Barcelona-EQU'), { core: 'Barcelona-EQU', state: null });
});

test('Scenario: cleanCore folds accents and punctuation', () => {
  assert.equal(cleanCore('São Paulo'), 'sao paulo');
  assert.equal(cleanCore('Grêmio'), 'gremio');
  assert.equal(cleanCore('Boavista Sport Club (antigo Esporte Clube Barreira)'), 'boavista sport club');
  assert.equal(cleanCore('Vasco da Gama'), 'vasco da gama');
});

test('Scenario: resolveTeam canonicalizes known clubs across spellings', () => {
  const cases: Array<[string, string | null]> = [
    ['Palmeiras-SP', 'Palmeiras'],
    ['Palmeiras - SP', 'Palmeiras'],
    ['Palmeiras', 'Palmeiras'],
    ['Sociedade Esportiva Palmeiras', 'Palmeiras'],
    ['Vasco', 'Vasco da Gama'],
    ['Vasco da Gama-RJ', 'Vasco da Gama'],
    ['Vasco Da Gama RJ', 'Vasco da Gama'],
    ['Atletico-MG', 'Atlético Mineiro'],
    ['Atlético-MG', 'Atlético Mineiro'],
    ['Atletico Mineiro', 'Atlético Mineiro'],
    ['Atlético Mineiro - MG', 'Atlético Mineiro'],
    ['Atletico-PR', 'Athletico Paranaense'],
    ['Athletico-PR', 'Athletico Paranaense'],
    ['Athletico Paranaense', 'Athletico Paranaense'],
    ['CA Parana', 'Athletico Paranaense'],
    ['Atletico-GO', 'Atlético Goianiense'],
    ['Flamengo-RJ', 'Flamengo'],
    ['Flamengo', 'Flamengo'],
    ['CR Flamengo', 'Flamengo'],
    ['Santos-SP', 'Santos'],
    ['Santos', 'Santos'],
    ['São Paulo', 'São Paulo'],
    ['Sao Paulo-SP', 'São Paulo'],
    ['Sport-PE', 'Sport Recife'],
    ['Sport Club do Recife', 'Sport Recife'],
    ['Ceara-CE', 'Ceará'],
    ['Ceará Sporting Club', 'Ceará'],
    ['Gremio-RS', 'Grêmio'],
    ['Grêmio - RS', 'Grêmio'],
  ];
  for (const [raw, expected] of cases) {
    assert.equal(resolveTeam(raw).canonical, expected, `canonical for "${raw}"`);
  }
});

test('Scenario: resolveTeam keeps distinct same-base clubs separate', () => {
  assert.notEqual(resolveTeam('Atletico-MG').key, resolveTeam('Atletico-PR').key);
  assert.notEqual(resolveTeam('Atletico-MG').key, resolveTeam('Atletico-GO').key);
  assert.notEqual(resolveTeam('Flamengo-RJ').key, resolveTeam('Flamengo - PI').key);
  assert.equal(resolveTeam('Flamengo - PI').canonical, 'Flamengo (PI)');
  assert.notEqual(resolveTeam('Santos-SP').key, resolveTeam('Santos - AP').key);
  assert.equal(resolveTeam('Santos - AP').canonical, 'Santos (AP)');
  assert.notEqual(resolveTeam('Botafogo-RJ').key, resolveTeam('Botafogo - PB').key);
  assert.notEqual(resolveTeam('Grêmio - RS').key, resolveTeam('Grêmio Barueri - SP').key);
  // Unknown clubs get a stable generic key and no canonical name.
  assert.equal(resolveTeam('Santos Laguna').canonical, null);
  assert.equal(resolveTeam('Santos Laguna').key, 'santos laguna');
});

test('Scenario: state hint from a separate column is applied', () => {
  // novo_campeonato provides Mandante_UF separately from the name.
  const ref = resolveTeam('Flamengo', 'RJ');
  assert.equal(ref.state, 'RJ');
  assert.equal(ref.canonical, 'Flamengo');
  const invalidHint = resolveTeam('Flamengo', 'ZZ');
  assert.equal(invalidHint.state, null);
});

test('Scenario: teamMatchesQuery handles variants and disambiguation', () => {
  const flamengoRj = resolveTeam('Flamengo-RJ');
  const flamengoPi = resolveTeam('Flamengo - PI');
  assert.ok(teamMatchesQuery(flamengoRj, 'Flamengo'));
  assert.ok(teamMatchesQuery(flamengoRj, 'flamengo-rj'));
  assert.ok(!teamMatchesQuery(flamengoPi, 'Flamengo'), 'Flamengo query must not match Flamengo-PI');
  assert.ok(teamMatchesQuery(flamengoPi, 'Flamengo-PI'));

  assert.ok(teamMatchesQuery(resolveTeam('Vasco da Gama-RJ'), 'Vasco'));
  assert.ok(teamMatchesQuery(resolveTeam('Vasco'), 'Vasco da Gama'));
  assert.ok(!teamMatchesQuery(resolveTeam('Atletico-PR'), 'Atletico Mineiro'));
  assert.ok(teamMatchesQuery(resolveTeam('Atletico-MG'), 'Atletico Mineiro'));
  assert.ok(teamMatchesQuery(resolveTeam('Atletico-MG'), 'Atlético-MG'));
  assert.ok(teamMatchesQuery(resolveTeam('Atletico-MG'), 'Atletico MG'));
  assert.ok(!teamMatchesQuery(resolveTeam('Atletico-PR'), 'Atletico MG'));
  // Bare ambiguous core matches all state variants of that base.
  assert.ok(teamMatchesQuery(resolveTeam('Atletico-MG'), 'Atletico'));
  assert.ok(teamMatchesQuery(resolveTeam('Atletico-PR'), 'Atletico'));
});

test('Scenario: dates parse from all dataset formats', () => {
  assert.equal(parseDate('2023-09-24'), '2023-09-24');
  assert.equal(parseDate('2012-05-19 18:30:00'), '2012-05-19');
  assert.equal(parseDate('2019-04-27T21:00:00'), '2019-04-27');
  assert.equal(parseDate('29/03/2003'), '2003-03-29');
  assert.equal(parseDate('01/05/2019'), '2019-05-01');
  assert.equal(parseDate('NA'), null);
  assert.equal(parseDate(''), null);
  assert.equal(parseDate('not a date'), null);
  assert.equal(parseDate('31/02/2019'), null, 'invalid day rejected');
});

test('Scenario: datetimes keep the time component', () => {
  assert.deepEqual(parseDateTime('2012-05-19 18:30:00'), {
    date: '2012-05-19',
    dateTime: '2012-05-19T18:30:00',
  });
  assert.deepEqual(parseDateTime('2023-09-24'), { date: '2023-09-24', dateTime: null });
  assert.deepEqual(parseDateTime('NA'), { date: null, dateTime: null });
});

test('Scenario: numeric coercion handles dataset quirks', () => {
  assert.equal(toNumber('3'), 3);
  assert.equal(toNumber('3.0'), 3);
  assert.equal(toNumber(' 12 '), 12);
  assert.equal(toNumber(''), null);
  assert.equal(toNumber('NA'), null);
  assert.equal(toNumber(undefined), null);
});

test('Scenario: FIFA positions map to groups', () => {
  assert.equal(positionGroup('GK'), 'GK');
  assert.equal(positionGroup('CB'), 'DF');
  assert.equal(positionGroup('LB'), 'DF');
  assert.equal(positionGroup('CDM'), 'MF');
  assert.equal(positionGroup('CAM'), 'MF');
  assert.equal(positionGroup('ST'), 'FW');
  assert.equal(positionGroup('LW'), 'FW');
  assert.equal(positionGroup('CF'), 'FW');
  assert.equal(positionGroup('ZZ'), null);
});
