/**
 * Natural-language router tests: the spec's "Sample Questions and Expected
 * Behaviors" table plus the capability example questions. Success criterion:
 * "At least 20 sample questions can be answered".
 */

import { beforeAll, describe, expect, it } from 'vitest';
import { loadDataStore, type DataStore } from '../src/datastore.js';
import { answerQuestion, extractTeams } from '../src/nlrouter.js';
import { foldText } from '../src/normalize.js';

let store: DataStore;

beforeAll(() => {
  store = loadDataStore();
}, 30_000);

/** Every question below must produce a non-empty, non-fallback answer. */
function assertAnswered(question: string, expectedRoute: string, ...mustContain: string[]) {
  const t0 = Date.now();
  const answer = answerQuestion(store, question);
  const elapsed = Date.now() - t0;
  expect(answer.route, question).toBe(expectedRoute);
  expect(answer.text.length, question).toBeGreaterThan(20);
  expect(answer.explanation.length, question).toBeGreaterThan(0);
  // Spec: simple lookups respond in < 2 seconds.
  expect(elapsed, question).toBeLessThan(2000);
  for (const fragment of mustContain) {
    expect(answer.text, `${question} — missing "${fragment}"`).toContain(fragment);
  }
}

describe('Feature: Simple lookups (spec sample questions)', () => {
  it('Scenario: "When did Flamengo last play Corinthians?"', () => {
    assertAnswered('When did Flamengo last play Corinthians?', 'head_to_head', 'Most recent meeting', 'Flamengo', 'Corinthians');
  });

  it('Scenario: "Who is Gabriel Barbosa?" (listed under his mononym "Gabriel")', () => {
    assertAnswered('Who is Gabriel Barbosa?', 'player_search', 'Gabriel');
  });

  it('Scenario: "What was the score?" follow-up is handled gracefully', () => {
    const answer = answerQuestion(store, 'What was the score?');
    expect(answer.route).toBe('fallback');
    expect(answer.text).toContain('could not map');
  });
});

describe('Feature: Relationship queries (spec sample questions)', () => {
  it('Scenario: "Which players play for Grêmio?"', () => {
    assertAnswered('Which players play for Grêmio?', 'player_search', 'Grêmio');
  });

  it('Scenario: "Show me all derbies in 2019"', () => {
    assertAnswered('Show me all derbies in 2019', 'derby_matches', 'Grenal');
  });

  it('Scenario: "What competitions has Palmeiras played in?"', () => {
    assertAnswered('What competitions has Palmeiras played in?', 'team_competitions', 'Copa Libertadores', 'Copa do Brasil');
  });
});

describe('Feature: Analytical queries (spec sample questions)', () => {
  it('Scenario: "Which team has the best home record?"', () => {
    assertAnswered('Which team has the best home record?', 'venue_records', 'Best home records', 'win rate');
  });

  it('Scenario: "Which team has the best away record?"', () => {
    assertAnswered('Which team has the best away record?', 'venue_records', 'Best away records');
  });

  it('Scenario: "Who are the top Brazilian players?"', () => {
    assertAnswered('Who are the top Brazilian players?', 'player_search', 'Neymar');
  });

  it('Scenario: "Compare the 2018 and 2019 seasons"', () => {
    assertAnswered('Compare the 2018 and 2019 seasons', 'season_comparison', '2018', '2019', 'Average goals per match');
  });
});

describe('Feature: Capability example questions (spec section "Required Capabilities")', () => {
  it('Scenario: "Show me all Flamengo vs Fluminense matches"', () => {
    assertAnswered('Show me all Flamengo vs Fluminense matches', 'head_to_head', 'Flamengo', 'Fluminense', 'head-to-head');
  });

  it('Scenario: "What matches did Palmeiras play in 2019?"', () => {
    assertAnswered('What matches did Palmeiras play in 2019?', 'match_search', 'Palmeiras', '2019');
  });

  it('Scenario: "Find all Copa do Brasil finals"', () => {
    assertAnswered('Find all Copa do Brasil finals', 'competition_phase', 'Copa do Brasil');
  });

  it('Scenario: "What is Corinthians\' home record in 2022?"', () => {
    assertAnswered("What is Corinthians' home record in 2022?", 'team_stats', 'Corinthians', 'Win rate');
  });

  it('Scenario: "Which team scored the most goals in Serie A 2019?"', () => {
    assertAnswered('Which team scored the most goals in Serie A 2019?', 'rankings', 'ranked by goalsFor', '2019');
  });

  it('Scenario: "Compare Palmeiras and Santos head-to-head"', () => {
    assertAnswered('Compare Palmeiras and Santos head-to-head', 'head_to_head', 'Palmeiras', 'Santos');
  });

  it('Scenario: "Find all Brazilian players in the dataset"', () => {
    assertAnswered('Find all Brazilian players in the dataset', 'player_search', '827');
  });

  it('Scenario: "Who are the highest-rated players at Flamengo?" (club absent from FIFA snapshot)', () => {
    assertAnswered('Who are the highest-rated players at Flamengo?', 'player_search', 'No players found for club "Flamengo"');
  });

  it('Scenario: "Show me all forwards from Grêmio"', () => {
    assertAnswered('Show me all forwards from Grêmio', 'player_search', 'Players matched', 'Grêmio');
  });

  it('Scenario: "Who won the 2019 Brasileirao?"', () => {
    assertAnswered('Who won the 2019 Brasileirao?', 'standings', 'Flamengo', '90 pts', 'Champion');
  });

  it('Scenario: "Show the 2018 Copa Libertadores bracket"', () => {
    assertAnswered('Show the 2018 Copa Libertadores bracket', 'competition_phase', '2018');
  });

  it('Scenario: "Which teams were relegated in 2020?"', () => {
    assertAnswered('Which teams were relegated in 2020?', 'standings', 'relegation zone');
  });

  it('Scenario: "What\'s the average goals per match in the Brasileirão?"', () => {
    assertAnswered("What's the average goals per match in the Brasileirão?", 'league_stats', 'Average goals per match');
  });

  it('Scenario: "Show me the biggest wins in the dataset"', () => {
    assertAnswered('Show me the biggest wins in the dataset', 'biggest_wins', 'margin');
  });
});

describe('Feature: Team extraction', () => {
  it('Scenario: team mentions are found in order, accents and suffixes ignored', () => {
    const teams = extractTeams(store, foldText('When did Flamengo last play São Paulo at Morumbi?'));
    const keys = teams.map((t) => t.key);
    expect(keys).toContain('flamengo');
    expect(keys).toContain('sao paulo');
    expect(keys.indexOf('flamengo')).toBeLessThan(keys.indexOf('sao paulo'));
  });

  it('Scenario: longer mentions win over shorter substrings', () => {
    const teams = extractTeams(store, foldText('Atlético-MG vs Atlético-PR'));
    const keys = teams.map((t) => t.key);
    expect(keys).toContain('atletico-mg');
    expect(keys).toContain('atletico-pr');
    expect(keys).toHaveLength(2);
  });

  it('Scenario: nicknames resolve', () => {
    const teams = extractTeams(store, foldText('Mengão vs the world'));
    expect(teams.map((t) => t.key)).toContain('flamengo');
  });
});

describe('Feature: Graceful degradation', () => {
  it('Scenario: unanswerable questions return a dataset overview, not an error', () => {
    const answer = answerQuestion(store, 'What is the airspeed velocity of an unladen swallow?');
    expect(answer.route).toBe('fallback');
    expect(answer.text).toContain('Brasileirao_Matches.csv');
  });

  it('Scenario: every routed answer completes in well under the latency budgets', () => {
    const questions = [
      'Who won the 2019 Brasileirao?',
      "What is Corinthians' home record in 2022?",
      'Show me the biggest wins in the dataset',
      'Find all Brazilian players in the dataset',
      "What's the average goals per match in the Brasileirão?",
    ];
    for (const q of questions) {
      const t0 = Date.now();
      answerQuestion(store, q);
      expect(Date.now() - t0, q).toBeLessThan(2000);
    }
  });
});