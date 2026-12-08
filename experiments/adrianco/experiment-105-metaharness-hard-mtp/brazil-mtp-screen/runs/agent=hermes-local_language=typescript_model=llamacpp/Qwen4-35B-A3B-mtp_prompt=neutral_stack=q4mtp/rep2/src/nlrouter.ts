/**
 * Natural-language question router.
 *
 * A deterministic, keyword/heuristic router that maps a free-form question
 * about Brazilian soccer onto the query engine. It exists so the MCP server
 * can offer a single `answer_question` tool alongside the structured tools —
 * LLM clients are free to call the structured tools directly instead.
 *
 * Extraction pipeline:
 *   1. Fold the question (lowercase, accents stripped) for matching.
 *   2. Extract seasons (4-digit years), competition, venue, nationality and
 *      position keywords.
 *   3. Extract team mentions by scanning for known club names/aliases with
 *      word-boundary checks (longest mention first, spans claimed to avoid
 *      partial overlaps).
 *   4. Route by intent keywords; fall back to a dataset overview.
 */

import { foldText } from './normalize.js';
import {
  biggestWins,
  clubPlayerSummary,
  competitionsForTeam,
  derbyMatches,
  headToHead,
  leagueStats,
  resolveTeam,
  searchMatches,
  searchPlayers,
  standings,
  teamRankings,
  teamStats,
  venueRecords,
  type TeamResolution,
} from './queries.js';
import {
  formatBiggestWins,
  formatClubSummary,
  formatCompetitionsForTeam,
  formatHeadToHead,
  formatLeagueStats,
  formatMatchLine,
  formatMatchList,
  formatPlayerSearch,
  formatRankings,
  formatStandings,
  formatTeamStats,
  resolveCompetition,
} from './format.js';
import { COMPETITION_NAMES, datasetInfo, type DataStore } from './datastore.js';
import type { CompetitionId, DatasetInfo, RoutedAnswer } from './types.js';

/** Cached team-mention index per store. */
const mentionCache = new WeakMap<DataStore, Array<{ mention: string; key: string }>>();

function buildMentionIndex(store: DataStore): Array<{ mention: string; key: string }> {
  const cached = mentionCache.get(store);
  if (cached) return cached;
  const mentions: Array<{ mention: string; key: string }> = [];
  const seen = new Set<string>();
  const add = (mention: string, key: string) => {
    const m = foldText(mention);
    if (m.length < 3) return;
    const id = `${m}\u0000${key}`;
    if (seen.has(id)) return;
    seen.add(id);
    mentions.push({ mention: m, key });
  };
  for (const key of store.matchesByTeam.keys()) {
    add(key, key);
    add(key.replace(/-/g, ' '), key);
    const display = store.teamDisplayNames.get(key);
    if (display) add(display, key);
  }
  // A few well-known nicknames.
  add('mengao', 'flamengo');
  add('timao', 'sao paulo');
  // Longest mentions first so "sao paulo" wins over shorter substrings.
  mentions.sort((a, b) => b.mention.length - a.mention.length);
  mentionCache.set(store, mentions);
  return mentions;
}

function isBoundary(ch: string | undefined): boolean {
  return ch === undefined || !/[a-z0-9]/.test(ch);
}

/** Find team mentions in a folded question; returns canonical keys in order of appearance. */
export function extractTeams(store: DataStore, foldedQuestion: string): TeamResolution[] {
  const found: Array<{ pos: number; res: TeamResolution }> = [];
  const claimed = new Array<boolean>(foldedQuestion.length).fill(false);
  for (const { mention, key } of buildMentionIndex(store)) {
    const idx = foldedQuestion.indexOf(mention);
    if (idx === -1) continue;
    const before = foldedQuestion[idx - 1];
    const after = foldedQuestion[idx + mention.length];
    if (!isBoundary(before) || !isBoundary(after)) continue;
    // Skip if this span was already claimed by a longer mention.
    let overlapped = false;
    for (let i = idx; i < idx + mention.length; i += 1) {
      if (claimed[i]) { overlapped = true; break; }
    }
    if (overlapped) continue;
    for (let i = idx; i < idx + mention.length; i += 1) claimed[i] = true;
    const res = resolveTeam(store, key);
    if (res && store.matchesByTeam.has(res.key)) found.push({ pos: idx, res });
  }
  found.sort((a, b) => a.pos - b.pos);
  const out: TeamResolution[] = [];
  const seenKeys = new Set<string>();
  for (const { res } of found) {
    if (seenKeys.has(res.key)) continue;
    seenKeys.add(res.key);
    out.push(res);
  }
  return out;
}

const SEASON_RE = /\b(19[89]\d|20[0-3]\d)\b/g;

function extractSeasons(question: string): number[] {
  const out: number[] = [];
  for (const m of question.matchAll(SEASON_RE)) {
    const y = Number(m[1]);
    if (!out.includes(y)) out.push(y);
  }
  return out;
}

/** Most recent season with data for a competition (or overall). */
function latestSeason(store: DataStore, competitionId?: CompetitionId): number | undefined {
  let max: number | undefined;
  const pool = competitionId ? store.matchesByCompetition.get(competitionId) : store.matches;
  if (!pool) return undefined;
  for (const m of pool) {
    if (m.season !== null && (max === undefined || m.season > max)) max = m.season;
  }
  return max;
}

const has = (q: string, ...words: string[]): boolean => words.some((w) => q.includes(w));

/**
 * Answer a natural-language question about Brazilian soccer.
 */
export function answerQuestion(store: DataStore, question: string): RoutedAnswer {
  const q = foldText(question);
  const seasons = extractSeasons(question);
  const competition = resolveCompetition(question);
  const teams = extractTeams(store, q);
  const season = seasons[0];

  const wantsRelegation = has(q, 'relegat', 'relegated', 'went down', 'dropped');
  const wantsChampion = has(q, 'who won', 'champion', 'winner', 'won the', 'win the');
  const wantsStandings = has(q, 'standing', 'table', 'classification', 'league position', 'final position');
  const h2hIntent = has(q, ' vs ', 'versus', ' against ', 'head to head', 'head-to-head', 'h2h', 'compare', 'played each other', 'each other', 'encounter', 'record against', ' met ');
  const lastMeeting = has(q, 'last play', 'most recent', 'latest', 'when did', 'when was the last', 'last time');
  const derbyIntent = has(q, 'derby', 'derbies', 'classico', 'clássico', 'rival', 'rivals', 'rivalry');
  const statsIntent = has(q, 'record', 'stats', 'statistics', 'how many', 'win rate', 'form', 'perform');
  const competitionsIntent = has(q, 'competitions', 'played in', 'participated', 'tournaments');
  const aggregateIntent = has(q, 'average goals', 'goals per match', 'home win rate', 'draw rate', 'total goals', 'average number of goals');
  const biggestWinIntent = has(q, 'biggest win', 'biggest wins', 'heaviest', 'thrashing', 'highest scoring', 'most goals in a match', 'largest win', 'worst defeat', 'worst loss');
  const mostGoalsIntent = has(q, 'most goals', 'scored the most', 'best attack');
  const bestVenueIntent = has(q, 'best home record', 'best away record', 'best home', 'best away');
  const playerIntent = has(q, 'player', 'players', 'who is', 'who are', 'squad', 'nationality', 'forwards', 'forward', 'midfielders', 'midfielder', 'defenders', 'defender', 'goalkeepers', 'goalkeeper', 'rating', 'ratings');
  const clubSummaryIntent = has(q, 'how many players', 'avg rating', 'average rating', 'players per club', 'number of players');
  const matchSearchIntent = has(q, 'matches', 'match', 'games', 'game', 'fixtures', 'results', 'played');

  // --- 1. Head-to-head (two teams) ---------------------------------------
  if (teams.length >= 2 && (h2hIntent || lastMeeting) && !wantsStandings) {
    const a = teams[0]!;
    const b = teams[1]!;
    const h2h = headToHead(store, a.display, b.display, { competitionId: competition });
    if ('error' in h2h) {
      return { route: 'head_to_head', explanation: 'Team resolution failed.', text: h2h.error };
    }
    let text: string;
    if (lastMeeting) {
      const latest = h2h.matches[0];
      text = latest
        ? `Most recent meeting between ${h2h.teamA} and ${h2h.teamB}:\n${formatMatchLine(store, latest)}\n\nOverall head-to-head in dataset: ${h2h.totalMatches} matches — ${h2h.teamA} ${h2h.aWins} wins, ${h2h.teamB} ${h2h.bWins} wins, ${h2h.draws} draws.`
        : `No meetings found between ${h2h.teamA} and ${h2h.teamB} in the dataset.`;
    } else {
      text = formatHeadToHead(store, h2h, 20);
    }
    return {
      route: 'head_to_head',
      explanation: `Found ${teams.length} team mentions and head-to-head intent; queried matches between ${h2h.teamA} and ${h2h.teamB}.`,
      text,
    };
  }

  // --- 2. Derbies ----------------------------------------------------------
  if (derbyIntent && teams.length < 2) {
    const derbies = derbyMatches(store, { season, competitionId: competition, limit: 5 });
    if (derbies.length > 0) {
      const lines: string[] = [];
      for (const d of derbies) {
        lines.push(`${d.derby}:`);
        for (const m of d.matches) lines.push(`  ${formatMatchLine(store, m, { showCompetition: false })}`);
      }
      return {
        route: 'derby_matches',
        explanation: 'Question mentions derbies/rivalries; listed recent matches between traditional rivals.',
        text: lines.join('\n'),
      };
    }
  }

  // --- 3. Standings / champion / relegation --------------------------------
  if ((wantsStandings || wantsChampion || wantsRelegation) && teams.length === 0) {
    const comp = competition ?? 'brasileirao-serie-a';
    const s = season ?? latestSeason(store, comp);
    if (s !== undefined) {
      const st = standings(store, s, comp, { markRelegation: wantsRelegation });
      if (!('error' in st)) {
        let text = formatStandings(st);
        if (wantsRelegation && st.relegationZone) {
          text += `\n\nComputed relegation zone (bottom 4 of the ${s} table): ${st.relegationZone.join(', ')}`;
        } else if (wantsChampion && st.champion) {
          text = `${st.champion} won the ${s} ${st.competition} (based on matches in the dataset).\n\n${text}`;
        }
        return {
          route: 'standings',
          explanation: `Standings intent detected; computed the ${s} ${st.competition} table from match results.`,
          text,
        };
      }
    }
  }

  // --- 4. Best home/away record -------------------------------------------
  if (bestVenueIntent) {
    const venue = has(q, 'away') ? 'away' : 'home';
    const rows = venueRecords(store, venue, { minPlayed: 10, limit: 10, season, competitionId: competition });
    const text = rows.length === 0
      ? 'No teams meet the minimum-played threshold for that filter.'
      : `Best ${venue} records (min 10 ${venue} matches${season ? `, ${season}` : ''}):\n` +
        rows.map((r, i) => `${i + 1}. ${r.team} - ${(r.record.winRate * 100).toFixed(1)}% win rate (${r.record.wins}W ${r.record.draws}D ${r.record.losses}L, GF ${r.record.goalsFor} / GA ${r.record.goalsAgainst})`).join('\n');
    return {
      route: 'venue_records',
      explanation: `Question asks about the best ${venue} record; ranked teams by ${venue} win rate.`,
      text,
    };
  }

  // --- 5. Biggest wins ------------------------------------------------------
  if (biggestWinIntent) {
    const wins = biggestWins(store, { competitionId: competition, season, limit: 10 });
    return {
      route: 'biggest_wins',
      explanation: 'Question asks about biggest wins; ranked matches by goal margin.',
      text: formatBiggestWins(wins),
    };
  }

  // --- 6. Most goals / rankings --------------------------------------------
  if (mostGoalsIntent && teams.length <= 1) {
    const comp = competition ?? 'brasileirao-serie-a';
    const s = season ?? latestSeason(store, comp);
    if (s !== undefined) {
      const metric = has(q, 'conceded', 'worst defense') ? 'goalsAgainst' : 'goalsFor';
      const rk = teamRankings(store, comp, s, metric, 10);
      if (!('error' in rk)) {
        return {
          route: 'rankings',
          explanation: `Question asks about most ${metric === 'goalsFor' ? 'goals scored' : 'goals conceded'}; ranked teams in the ${s} ${rk.competition}.`,
          text: formatRankings(rk),
        };
      }
    }
  }

  // --- 7. Aggregate league stats -------------------------------------------
  if (aggregateIntent) {
    const stats = leagueStats(store, { competitionId: competition, season });
    return {
      route: 'league_stats',
      explanation: 'Question asks for aggregate statistics; computed league-wide stats.',
      text: formatLeagueStats(stats),
    };
  }

  // --- 8. Team stats ---------------------------------------------------------
  if (teams.length === 1 && (statsIntent || has(q, 'home record', 'away record', 'wins', 'losses', 'draws', 'goals scored', 'goals conceded'))) {
    const t = teams[0]!;
    const venue = has(q, 'home', 'casa') && !has(q, 'away', 'fora') ? 'home'
      : has(q, 'away', 'fora') && !has(q, 'home', 'casa') ? 'away'
        : 'all';
    const stats = teamStats(store, t.display, { season, competitionId: competition, venue });
    if (!('error' in stats)) {
      return {
        route: 'team_stats',
        explanation: `Single team mention + statistics intent; computed the record for ${stats.team}.`,
        text: formatTeamStats(stats),
      };
    }
  }

  // --- 9. Team competitions ---------------------------------------------------
  if (teams.length === 1 && competitionsIntent) {
    const t = teams[0]!;
    const comps = competitionsForTeam(store, t.display);
    if (!('error' in comps)) {
      return {
        route: 'team_competitions',
        explanation: `Single team mention + competitions intent; listed competitions for ${comps.team}.`,
        text: formatCompetitionsForTeam(comps),
      };
    }
  }

  // --- 10. Player queries ------------------------------------------------------
  const nationality = has(q, 'brazilian', 'brazilians') ? 'Brazil' : undefined;
  const position =
    has(q, 'forwards', 'forward', 'strikers', 'striker', 'attackers', 'wingers') ? 'Forward'
      : has(q, 'midfielders', 'midfielder') ? 'Midfielder'
        : has(q, 'defenders', 'defender', 'backs') ? 'Defender'
          : has(q, 'goalkeepers', 'goalkeeper', 'keepers') ? 'Goalkeeper'
            : undefined;

  if (playerIntent || clubSummaryIntent) {
    // Club squad summary: "how many players at X", "players at X", "avg rating"
    if (clubSummaryIntent && teams.length >= 1) {
      const rows = clubPlayerSummary(store, {
        nationality,
        brazilianClubsOnly: has(q, 'brazilian clubs') && !nationality ? true : undefined,
        limit: 30,
      });
      return {
        route: 'club_player_summary',
        explanation: 'Question asks about player counts/ratings per club.',
        text: formatClubSummary(rows),
      };
    }

    // "who is X" / name lookup
    let nameCandidate: string | undefined;
    const whoIs = question.match(/who is ([^?]+)/i) ?? question.match(/who are ([^?]+)/i) ?? question.match(/tell me about ([^?]+)/i);
    if (whoIs) {
      nameCandidate = whoIs[1]!
        .replace(/\b(player|players|from|in|at|the|a|an)\b.*$/i, '')
        .replace(/[^A-Za-zÀ-ÿ' .-]/g, '')
        .trim();
      if (nameCandidate.length < 3) nameCandidate = undefined;
    }

    const clubName = teams.length >= 1 ? teams[teams.length - 1]!.display : undefined;
    const result = searchPlayers(store, {
      name: nameCandidate,
      nationality,
      club: clubName,
      position,
      minOverall: has(q, 'highest rated', 'best rated', 'top rated') ? 80 : undefined,
      sortBy: has(q, 'youngest', 'young') ? 'age' : 'overall',
      order: has(q, 'youngest', 'young') ? 'asc' : 'desc',
      limit: 25,
    });

    if (result.totalMatched === 0) {
      // Graceful fallbacks: unknown club -> show Brazilian clubs that exist.
      if (clubName && !nationality && !position) {
        const suggestions = clubPlayerSummary(store, { nationality: 'Brazil', brazilianClubsOnly: true, limit: 15 });
        return {
          route: 'player_search',
          explanation: `No players found for club "${clubName}" in the FIFA dataset; suggesting Brazilian clubs that are present.`,
          text: `No players found for club "${clubName}" in the dataset (FIFA 2019 snapshot).\n\nBrazilian clubs present in the player data:\n${formatClubSummary(suggestions)}`,
        };
      }
      if (nameCandidate) {
        // FIFA lists some players by mononym ("Gabriel" = Gabriel Barbosa).
        // Try the surname, the given name, and an exact mononym match.
        const tokens = nameCandidate.split(/\s+/).filter(Boolean);
        const surname = tokens.length > 1 ? tokens[tokens.length - 1] : nameCandidate;
        const given = tokens.length > 1 ? tokens[0]! : undefined;
        const surnameResults = searchPlayers(store, { name: surname, limit: 10 });
        const givenResults = given ? searchPlayers(store, { name: given, limit: 25 }) : undefined;
        const foldedGiven = given ? foldText(given) : '';
        const mononym = givenResults?.players.find((p) => foldText(p.name) === foldedGiven);
        if (mononym) {
          const line = formatPlayerSearch({ players: [mononym], totalMatched: 1, returned: 1 });
          return {
            route: 'player_search',
            explanation: `No player named "${nameCandidate}"; exact mononym match "${mononym.name}" in the FIFA dataset.`,
            text: `"${nameCandidate}" appears in the dataset under the name "${mononym.name}" (FIFA players are often listed by a single name):\n\n${line}`,
          };
        }
        const merged = [...surnameResults.players];
        for (const p of givenResults?.players ?? []) {
          if (!merged.some((m) => m.id === p.id)) merged.push(p);
        }
        merged.sort((a, b) => (b.overall ?? -1) - (a.overall ?? -1));
        const combined = { players: merged.slice(0, 10), totalMatched: merged.length, returned: Math.min(10, merged.length) };
        return {
          route: 'player_search',
          explanation: `No player named "${nameCandidate}"; showing players matching "${surname}"${given ? ` or "${given}"` : ''}.`,
          text: combined.totalMatched > 0
            ? `No player found named "${nameCandidate}". Closest matches by name:\n\n${formatPlayerSearch(combined)}`
            : `No player found named "${nameCandidate}" in the dataset.`,
        };
      }
    }
    return {
      route: 'player_search',
      explanation: 'Player-related intent; filtered the FIFA player database.',
      text: `Players matched: ${result.totalMatched}${result.note ? ` (showing ${result.returned})` : ''}\n\n${formatPlayerSearch(result)}`,
    };
  }

  // --- 11. Single-team match search ------------------------------------------
  if (teams.length === 1 && matchSearchIntent) {
    const t = teams[0]!;
    const result = searchMatches(store, {
      team: t.display,
      competitionId: competition,
      season,
      phase: has(q, 'final', 'finals') ? 'finals' : undefined,
      limit: 50,
    });
    return {
      route: 'match_search',
      explanation: `Single team mention + match intent; searched matches for ${t.display}.`,
      text: formatMatchList(store, result),
    };
  }

  // --- 12. Competition finals / bracket --------------------------------------
  // Finals queries without an explicit season scan ALL seasons: the most recent
  // edition in a file may be truncated (e.g. the 2021 Copa do Brasil data stops
  // at round 4), so "latest season" would wrongly report no finals at all.
  if (competition && has(q, 'final', 'finals', 'bracket', 'knockout')) {
    const result = searchMatches(store, {
      competitionId: competition,
      season,
      phase: has(q, 'bracket', 'knockout') ? 'knockout' : 'finals',
      limit: 50,
    });
    return {
      route: 'competition_phase',
      explanation: `Competition + finals/bracket intent; filtered ${season !== undefined ? season : 'all seasons of'} ${COMPETITION_NAMES[competition]} matches.`,
      text: formatMatchList(store, result),
    };
  }

  // --- 13. Two seasons comparison --------------------------------------------
  if (seasons.length >= 2) {
    const [y1, y2] = seasons;
    const comp = competition ?? 'brasileirao-serie-a';
    const s1 = leagueStats(store, { competitionId: comp, season: y1 });
    const s2 = leagueStats(store, { competitionId: comp, season: y2 });
    const text = [
      `Season comparison — ${COMPETITION_NAMES[comp]}:`,
      '',
      formatLeagueStats(s1),
      '',
      formatLeagueStats(s2),
    ].join('\n');
    return {
      route: 'season_comparison',
      explanation: `Two seasons mentioned (${y1}, ${y2}); compared aggregate stats.`,
      text,
    };
  }

  // --- 14. General match search with competition/season only ------------------
  if ((competition || season !== undefined) && matchSearchIntent) {
    const result = searchMatches(store, { competitionId: competition, season, limit: 50 });
    return {
      route: 'match_search',
      explanation: 'Competition/season filter without a specific intent; listed matching matches.',
      text: formatMatchList(store, result),
    };
  }

  // --- Fallback ----------------------------------------------------------------
  const info = datasetInfo(store);
  return {
    route: 'fallback',
    explanation: 'No specific intent matched; returning a dataset overview.',
    text:
      'I could not map that question to a specific query. Here is an overview of the available data:\n\n' +
      formatDatasetOverview(info) +
      '\n\nTry questions like: "Who won the 2019 Brasileirao?", "Show me all Flamengo vs Fluminense matches", ' +
      '"What is Corinthians\' home record in 2022?", "Find all Brazilian forwards", "What\'s the average goals per match in the Brasileirão?".',
  };
}

function formatDatasetOverview(info: DatasetInfo): string {
  return info.files.map((f) => `- ${f.file} [${f.competition}]: ${f.rows} rows, seasons ${f.seasonRange}`).join('\n');
}