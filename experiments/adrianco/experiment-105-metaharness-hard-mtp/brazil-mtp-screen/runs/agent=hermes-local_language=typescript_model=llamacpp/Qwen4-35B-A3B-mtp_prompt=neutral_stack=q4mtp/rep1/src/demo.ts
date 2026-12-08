/**
 * Demo: answers 25 sample questions from the specification through the same
 * query layer the MCP tools use, printing each question with its formatted
 * answer. Run with: npm run demo
 *
 * The sample-question test suite (tests/sample-questions.test.ts) runs the
 * same list and asserts on the results.
 */

import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { DataStore } from './data.ts';
import {
  formatDataOverview,
  formatDatasetStats,
  formatHeadToHead,
  formatMatchLine,
  formatMatchSearch,
  formatPlayerDetails,
  formatPlayerSearch,
  formatPlayerStats,
  formatRankings,
  formatRelegation,
  formatStandings,
  formatTeamCompetitions,
  formatTeamStats,
} from './format.ts';
import {
  computeStandings,
  datasetStats,
  emptyClubMessage,
  findPlayersByName,
  headToHead,
  inferRelegation,
  playerStats,
  searchMatches,
  searchPlayers,
  teamCompetitions,
  teamRankings,
  teamStats,
} from './queries.ts';

export interface DemoAnswer {
  question: string;
  tool: string;
  answer: string;
}

/** Run the full sample-question suite against a store. */
export function runSampleQuestions(store: DataStore): DemoAnswer[] {
  const out: DemoAnswer[] = [];
  const ask = (question: string, tool: string, fn: () => string): void => {
    out.push({ question, tool, answer: fn() });
  };

  // --- Simple lookups -----------------------------------------------------
  ask(
    'Show me all Flamengo vs Fluminense matches',
    'head_to_head',
    () => formatHeadToHead(headToHead(store, 'Flamengo', 'Fluminense')),
  );
  ask(
    'When did Flamengo last play Corinthians, and what was the score?',
    'head_to_head',
    () => {
      const res = headToHead(store, 'Flamengo', 'Corinthians');
      if (!res.lastMatch) return 'No matches between Flamengo and Corinthians in the dataset.';
      return `Most recent meeting: ${formatMatchLine(res.lastMatch)}`;
    },
  );
  ask(
    'Who is Gabriel Barbosa?',
    'player_details',
    () => {
      const players = findPlayersByName(store, 'Gabriel Barbosa');
      if (players.length === 0) {
        const gabriel = searchPlayers(store, { name: 'Gabriel', limit: 5 });
        return gabriel.total > 0
          ? `Gabriel Barbosa is not in the FIFA extract. Players named Gabriel that ARE present:\n${formatPlayerSearch(gabriel)}`
          : 'Gabriel Barbosa is not in the FIFA extract.';
      }
      return formatPlayerDetails(players);
    },
  );
  ask(
    'How many matches are in each dataset?',
    'list_data_sources',
    () => formatDataOverview(store),
  );

  // --- Match queries ------------------------------------------------------
  ask(
    'What matches did Palmeiras play in 2023?',
    'search_matches',
    () => formatMatchSearch(searchMatches(store, { team: 'Palmeiras', season: 2023, limit: 60 })),
  );
  ask(
    'Find all Copa do Brasil finals',
    'search_matches',
    () =>
      formatMatchSearch(
        searchMatches(store, { family: 'copa-do-brasil', round: '8', limit: 50 }),
      ),
  );
  ask(
    'Show me all derbies in 2023',
    'search_matches',
    () => formatMatchSearch(searchMatches(store, { derbyOnly: true, season: 2023, limit: 60 })),
  );
  ask(
    'Show the 2018 Copa Libertadores final',
    'search_matches',
    () =>
      formatMatchSearch(
        searchMatches(store, { family: 'libertadores', season: 2018, stage: 'final', limit: 10 }),
      ),
  );
  ask(
    'What matches did Grêmio play in the 2014 Libertadores group stage?',
    'search_matches',
    () =>
      formatMatchSearch(
        searchMatches(store, { team: 'Grêmio', family: 'libertadores', season: 2014, stage: 'group stage', limit: 20 }),
      ),
  );

  // --- Team queries -------------------------------------------------------
  ask(
    "What is Corinthians' home record in 2022?",
    'team_stats',
    () => formatTeamStats(teamStats(store, 'Corinthians', { season: 2022, venue: 'home' })),
  );
  ask(
    'What is Palmeiras\' record in 2023?',
    'team_stats',
    () => formatTeamStats(teamStats(store, 'Palmeiras', { season: 2023 })),
  );
  ask(
    'What competitions has Palmeiras played in?',
    'team_competitions',
    () => formatTeamCompetitions(teamCompetitions(store, 'Palmeiras')),
  );
  ask(
    'Compare Palmeiras and Santos head-to-head',
    'head_to_head',
    () => formatHeadToHead(headToHead(store, 'Palmeiras', 'Santos')),
  );
  ask(
    'Which team scored the most goals in Serie A 2023?',
    'team_rankings',
    () =>
      formatRankings(
        teamRankings(store, { metric: 'goals_for', family: 'brasileirao', season: 2023, limit: 5 }),
      ),
  );
  ask(
    'Which team has the best away record?',
    'team_rankings',
    () =>
      formatRankings(
        teamRankings(store, { metric: 'away_win_rate', minMatches: 10, limit: 5, brazilianOnly: true }),
      ),
  );
  ask(
    'Which team has the best home record in the 2019 Brasileirao?',
    'team_rankings',
    () =>
      formatRankings(
        teamRankings(store, {
          metric: 'home_win_rate', family: 'brasileirao', season: 2019, minMatches: 10, limit: 5,
        }),
      ),
  );

  // --- Competition queries ------------------------------------------------
  ask(
    'Who won the 2019 Brasileirao?',
    'standings',
    () => formatStandings(computeStandings(store, 'brasileirao', 2019), 5),
  );
  ask(
    'Which teams were relegated in 2020?',
    'relegations',
    () => formatRelegation(inferRelegation(store, 'brasileirao', 2020)),
  );
  ask(
    'Show the top 5 of the 2003 Brasileirao table',
    'standings',
    () => formatStandings(computeStandings(store, 'brasileirao', 2003), 5),
  );

  // --- Statistical analysis ------------------------------------------------
  ask(
    "What's the average goals per match in the Brasileirao?",
    'dataset_stats',
    () => formatDatasetStats(datasetStats(store, { family: 'brasileirao' })),
  );
  ask(
    'Show me the biggest wins in the dataset',
    'dataset_stats',
    () => formatDatasetStats(datasetStats(store, { topN: 5 })),
  );
  ask(
    'Compare the 2018 and 2019 Brasileirao seasons',
    'dataset_stats',
    () =>
      formatDatasetStats(
        datasetStats(store, { family: 'brasileirao', compareSeasons: [2018, 2019] }),
      ),
  );

  // --- Player queries ------------------------------------------------------
  ask(
    'Find all Brazilian players in the dataset',
    'search_players',
    () => formatPlayerSearch(searchPlayers(store, { nationality: 'Brazil', limit: 10 })),
  );
  ask(
    'Who are the top Brazilian players?',
    'search_players',
    () => formatPlayerSearch(searchPlayers(store, { nationality: 'Brazil', sortBy: 'overall', limit: 10 })),
  );
  ask(
    'Who are the highest-rated players at Cruzeiro?',
    'search_players',
    () => formatPlayerSearch(searchPlayers(store, { club: 'Cruzeiro', sortBy: 'overall', limit: 5 })),
  );
  ask(
    'Who are the highest-rated players at Flamengo?',
    'search_players',
    () => {
      const res = searchPlayers(store, { club: 'Flamengo', limit: 10 });
      return res.total === 0 ? emptyClubMessage(store, 'Flamengo') : formatPlayerSearch(res);
    },
  );
  ask(
    'Show me all forwards from Santos',
    'search_players',
    () => {
      const res = searchPlayers(store, { club: 'Santos', positionFamily: 'FW', limit: 20 });
      return res.total === 0 ? emptyClubMessage(store, 'Santos') : formatPlayerSearch(res);
    },
  );
  ask(
    'Brazilian players at Brazilian clubs: how many per club?',
    'player_stats',
    () => formatPlayerStats(playerStats(store, { nationality: 'Brazil', brazilianClubOnly: true })),
  );

  return out;
}

function main(): void {
  const store = new DataStore(process.argv[2]);
  const answers = runSampleQuestions(store);
  console.log(`Brazilian Soccer MCP — ${answers.length} sample questions\n`);
  answers.forEach((a, i) => {
    console.log('='.repeat(78));
    console.log(`Q${i + 1}. ${a.question}   [tool: ${a.tool}]`);
    console.log('-'.repeat(78));
    console.log(a.answer);
    console.log('');
  });
}

const isMain =
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href;
if (isMain) {
  main();
}