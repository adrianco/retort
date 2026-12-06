# Brazilian Soccer MCP

A Model Context Protocol (MCP) server that exposes a queryable knowledge
graph over Brazilian soccer data, so an LLM can answer natural-language
questions about players, teams, matches and competitions.

Implements the specification in `brazilian-soccer-mcp-guide.md` (== `TASK.md`).

## Specification

brazilian-soccer-mcp-guide.md

## Data Sources

Kaggle data can't be downloaded without an account so these (freely available with attribution) data sets have been downloaded for use here:

https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro
- License: Attribution 4.0 International (CC BY 4.0)
- data/kaggle/Brasileirao_Matches.csv (4,180 matches, 2012–2022)
- data/kaggle/Brazilian_Cup_Matches.csv (1,337 matches, 2012–2021)
- data/kaggle/Libertadores_Matches.csv (1,255 matches, 2013–2022)

https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches
- License: CC0: Public Domain
- data/kaggle/BR-Football-Dataset.csv (10,296 matches, 2014–2023)

https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019
- License: World Bank - Attribution 4.0 International (CC BY 4.0)
- data/kaggle/novo_campeonato_brasileiro.csv (6,886 matches, 2003–2019)

https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data
- License: Apache 2.0
- data/kaggle/fifa_data.csv (18,207 players)

## Quick start

```bash
npm install
npm run build
node dist/index.js        # stdio MCP server
```

The server loads all six datasets once at startup (~0.3 s; 23,954 matches,
18,207 players) and reports readiness on stderr. Data directory resolution:
`$SOCCER_DATA_DIR`, then `./data/kaggle` relative to cwd, then the bundled
`data/kaggle`.

```bash
npm test                  # typecheck + full test suite (126 tests)
npm run test:only         # tests without the typecheck step
npm run dev               # run from source via tsx
```

## Architecture

```
src/
  csv.ts            dependency-free RFC 4180 CSV parser (BOM, quoted fields,
                    embedded newlines, CRLF/LF)
  registry.ts       canonical club registry: 725 raw team strings in the data
                    fold onto ~80 canonical clubs, while keeping distinct clubs
                    with shared base names separate (Atletico-MG vs Atletico-PR
                    vs Atletico-GO; Botafogo-RJ vs Botafogo-PB vs Botafogo-SP)
  aliasLookup.ts    state-aware alias resolution ("Flamengo" → RJ, never PI)
  normalize.ts      accent folding, state extraction (only with a separator,
                    so "Internacional" never becomes "Internacion"), team query
                    matching, date parsing (ISO and DD/MM/YYYY)
  store.ts          DataStore: loads all six CSVs, tags every record with its
                    source file, dedupes cross-source duplicate fixtures, and
                    picks the most complete source per competition+season
  queries/
    matches.ts      searchMatches, headToHead, lastMeeting, competitionsOfTeam
    teams.ts        teamStats, teamRanking (aggregate record, venue splits,
                    per-competition breakdowns)
    players.ts      findPlayer, searchPlayers (name/club/nationality/position
                    filters), braziliansAtBrazilianClubs
    competitions.ts getStandings (3-points-per-win tables derived from raw
                    matches, with incomplete-season flags), participantsChange
                    (relegation/promotion between seasons), competitionOverview
    stats.ts        leagueSummary, biggestWins, highestScoringMatches,
                    compareSeasons, bestVenueRecord, recentForm
  format.ts         plain-text report renderers matching the spec's examples
  server.ts         MCP server factory: 17 tools + 3 resources wired to the
                    query layer
  index.ts          stdio entry point
test/               node:test + node:assert BDD-style suites, run via tsx
```

### MCP surface

Tools (all read-only, all return human-readable text reports):

- `list_datasets` — dataset catalog with row counts, seasons, competitions
- `search_matches` — filter by team, opponent, competition, season, round,
  stage, date range, venue
- `head_to_head`, `last_meeting` — match-up records between two clubs
- `team_stats`, `team_ranking`, `team_competitions`, `team_form`
- `get_standings` — league tables computed from match results
- `season_change` — which teams were relegated / promoted between seasons
- `search_players`, `get_player`, `brazilians_at_clubs`
- `league_summary`, `biggest_wins`, `season_comparison`, `best_venue_record`

Resources:

- `brazilian-soccer://datasets` — dataset catalog
- `brazilian-soccer://competitions` — competitions with season ranges
- `brazilian-soccer://teams` — canonical club list

### Data-handling decisions

- **Team identity.** The sources spell the same club many ways
  (`Palmeiras-SP`, `Palmeiras - SP`, `Palmeiras`). A canonical registry with
  state constraints resolves them; clubs that merely share a base name are
  kept distinct via state-qualified keys.
- **Source coherence.** Standings and aggregates always use one source file
  per competition+season (the one with the most fixtures), because the three
  Brasileirão sources cover partially distinct fixture sets — mixing them
  would produce unphysical seasons (>38 matches per team).
- **Deduplication.** Cross-source duplicate fixtures (same competition,
  season, both teams, scoreline) collapse to one record; kickoff dates can
  differ across sources and scores agree wherever sources overlap.
- **Honest empties.** Queries that match nothing (e.g. "players at Flamengo"
  — FIFA 19 has no Flamengo) return an explicit empty result rather than
  leaking near-matches from other clubs.

## Testing

`npm test` runs the TypeScript typecheck over `src/` and `test/`, then the
suite:

- unit suites per module (CSV parsing, normalization, store, queries)
- BDD scenario suites reproducing every sample question from the spec
  (champions, head-to-heads, relegation, averages, venue records, form, …)
- end-to-end MCP protocol tests: a real `Client` over `InMemoryTransport`
  exercises `tools/list`, `tools/call`, `resources/list`, `resources/read`
- performance tests asserting the spec's latency budgets (simple lookups
  < 2 s, aggregates < 5 s)

Known data caveats encoded as tests: the 2003 historical season is flagged
`complete: false` (mixed match counts per team), and FIFA 19 contains no
Flamengo/Palmeiras/São Paulo/Corinthians squads.
