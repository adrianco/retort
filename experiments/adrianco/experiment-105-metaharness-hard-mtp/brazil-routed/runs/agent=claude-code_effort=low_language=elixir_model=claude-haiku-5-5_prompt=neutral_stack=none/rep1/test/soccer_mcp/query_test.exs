# Context: BDD-style tests for SoccerMcp.Query statistics over fixture data.
defmodule SoccerMcp.QueryTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.{Query, Fixtures}

  setup do
    %{data: Fixtures.data()}
  end

  describe "find_matches/2" do
    test "Given two teams, Then only their head-to-head matches are returned, newest first", %{
      data: d
    } do
      games = Query.find_matches(d.matches, team: "flamengo", opponent: "fluminense")
      assert Enum.map(games, & &1.date) == [~D[2023-09-03], ~D[2023-05-28]]
    end

    test "Given a season and competition, Then results are narrowed", %{data: d} do
      assert length(Query.find_matches(d.matches, team: "palmeiras", season: 2023)) == 5
      assert length(Query.find_matches(d.matches, competition: "copa do brasil")) == 2
    end

    test "Given a round word, Then the cup final is found", %{data: d} do
      [final] = Query.find_matches(d.matches, competition: "Copa", round: "final")
      assert final.home == "flamengo"
    end

    test "Given a cup with numbered rounds and no label, Then the last two-leg round is the final" do
      rows = fn r ->
        %{
          competition: "Copa do Brasil",
          season: 2019,
          date: ~D[2019-01-01],
          round: r,
          stage: nil,
          home: "a#{r}",
          away: "b#{r}",
          home_goals: 1,
          away_goals: 0
        }
      end

      matches = [rows.("1"), rows.("1"), rows.("2"), rows.("2"), rows.("3")]
      finals = Query.find_matches(matches, round: "final")
      assert Enum.map(finals, & &1.round) == ["3"]
    end

    test "Given a venue filter, Then only home or away games are returned", %{data: d} do
      assert length(Query.find_matches(d.matches, team: "flamengo", venue: :home)) == 4
      assert length(Query.find_matches(d.matches, team: "flamengo", venue: :away)) == 3
    end
  end

  describe "record/2" do
    test "Given Flamengo's 2023 games, Then W/D/L, goals and win rate are correct", %{data: d} do
      games =
        Query.find_matches(d.matches, team: "flamengo", season: 2023, competition: "brasileirao")

      r = Query.record(games, "flamengo")
      assert %{played: 4, wins: 2, draws: 1, losses: 1, goals_for: 5, goals_against: 3} = r
      assert r.win_rate == 50.0
    end
  end

  describe "head_to_head/3" do
    test "Given Flamengo vs Palmeiras, Then the record is from Flamengo's view", %{data: d} do
      %{record: r, matches: games} = Query.head_to_head(d.matches, "flamengo", "palmeiras")
      assert length(games) == 2
      assert {r.wins, r.draws, r.losses} == {1, 1, 0}
    end
  end

  describe "standings/3" do
    test "Given the 2023 Brasileirão, Then points and tie-breaks produce a table", %{data: d} do
      [first | _] = table = Query.standings(d.matches, "Brasileirao", 2023)
      assert first.team == "flamengo"
      assert first.points == 7
      assert Enum.map(table, & &1.team) == ["flamengo", "palmeiras", "fluminense", "corinthians"]
    end
  end

  describe "league_summary/1" do
    test "Given the 2019 Brasileirão, Then goals per match and biggest wins are computed", %{
      data: d
    } do
      matches = Query.find_matches(d.matches, competition: "Brasileirao", season: 2019)
      s = Query.league_summary(matches)
      assert s.matches == 2
      assert s.goals_per_match == 3.5
      assert hd(s.biggest_wins).home == "flamengo"
      assert s.home_win_pct == 50.0
      assert s.draw_pct == 50.0
    end
  end

  describe "search_players/2" do
    test "Given a club filter, Then players are sorted by overall rating", %{data: d} do
      players = Query.search_players(d.players, club: "flamengo")
      assert Enum.map(players, & &1.name) == ["Arrascaeta", "Gabriel Barbosa"]
    end

    test "Given nationality and minimum rating, Then only matching Brazilians return", %{data: d} do
      names =
        d.players
        |> Query.search_players(nationality: "brazil", min_overall: 85)
        |> Enum.map(& &1.name)

      assert names == ["Alisson", "Casemiro"]
    end

    test "Given a position, Then it matches exactly, case-insensitively", %{data: d} do
      assert [%{name: "Alisson"}] = Query.search_players(d.players, position: "gk")
    end
  end
end
