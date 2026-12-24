# BDD Scenarios

The Go tests in `data_test.go`, `normalize_test.go` and `mcp_test.go` are
written against the scenarios below (Given fixture / real data, When a
tool or `ask` is called, Then the result matches). Run with `go test ./...`.

Feature: Match Queries

  Scenario: Find matches between two teams
    Given the match data is loaded
    When I search for matches between "Flamengo" and "Fluminense"
    Then I should receive a list of matches
    And each match should have date, scores, and competition
    (TestSearchMatchesByTeamAndOpponent, TestRealHeadToHeadFlamengoFluminense)

  Scenario: Get team statistics
    Given the match data is loaded
    When I request statistics for "Palmeiras" in season "2023"
    Then I should receive wins, losses, draws, and goals
    (TestHeadToHeadAndTeamStats)

  Scenario: Team name variations are normalised
    Given teams appear as "Palmeiras-SP", "Palmeiras", "São Paulo",
    "Atletico-PR", "Botafogo RJ" and "Botafogo PB"
    When I normalise them
    Then the first five forms map to canonical clubs and "Botafogo PB"
    stays distinct from "Botafogo RJ"
    (TestNormalizeTeamVariants)

Feature: Competition Queries

  Scenario: Standings are calculated from match results
    Given Brasileirão matches for 2019
    When I request the standings
    Then Flamengo is first with 90 points from 38 games
    (TestRealStandingsKnownChampions: also 2012 Fluminense 77,
    2022 Palmeiras 85, 2005 Corinthians 81)

Feature: Player Queries

  Scenario: Find players by nationality and club
    Given the FIFA player data is loaded
    When I search for Brazilian players
    Then Neymar Jr is first (overall 92)
    And searching by club "Santos" returns Santos players
    (TestRealPlayerSearch, TestPlayersFixture)

Feature: MCP Protocol

  Scenario: MCP client lists and calls tools over stdio
    Given a JSON-RPC initialize request
    When I call tools/list and tools/call
    Then the server responds with tool definitions and results,
    and notifications receive no response
    (TestMCPInitializeAndToolsList, TestStdioRoundTrip)
