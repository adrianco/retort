defmodule SoccerTest do
  use ExUnit.Case

  setup_all do
    %{data: Data.load()}
  end

  defp ask(d, tool, q),
    do: Soccer.query(d, tool, Map.new(q, fn {k, v} -> {Atom.to_string(k), v} end))

  test "all sources are independently searchable", %{data: d} do
    for {s, n} <- [league: 4180, historical: 6886, extended: 10296, cup: 1337, libertadores: 1255] do
      assert ask(d, "matches", source: Atom.to_string(s)).total == n
    end

    assert ask(d, "players", []).total == 18207
    assert hd(ask(d, "matches", source: "extended", details: true).items).raw["home_corner"]
  end

  test "Fla-Flu returned in both directions with dated results", %{data: d} do
    q = [
      team: "Clube de Regatas do Flamengo",
      opponent: "Fluminense-RJ",
      derby: true,
      competition: "Serie A",
      season: 2019
    ]

    ms = ask(d, "matches", q).items
    assert length(ms) == 2
    assert Enum.sort(Enum.map(ms, & &1.home)) == ["flamengo", "fluminense"]

    assert Enum.all?(
             ms,
             &(&1.date >= "2019-01-01" and is_integer(&1.home_goal) and is_integer(&1.away_goal))
           )

    assert hd(ask(d, "statistics", q)["all"].records).played == 2
  end

  test "historical dates and inclusive bounds", %{data: d} do
    assert [%{home: "guarani", away: "vasco", home_goal: 4, away_goal: 2}] =
             ask(d, "matches", team: "Vasco da Gama-RJ", from: "29/03/2003", to: "2003-03-29").items
  end

  test "league standings count overlapping results once", %{data: d} do
    assert [%{team: "flamengo", points: 90, wins: 28, draws: 6, losses: 4, played: 38} | _] =
             ask(d, "standings", competition: "Brasileirão", season: 2019).items

    assert [%{played: 19}] =
             ask(d, "standings",
               competition: "Serie A",
               season: 2022,
               team: "Sport Club Corinthians Paulista",
               venue: "home"
             ).items

    assert ask(d, "statistics", competition: "Serie A", group_by: "season")[2023].played == 377
  end

  test "team trends and scoring leaders", %{data: d} do
    assert %{"Brasileirão" => %{records: [%{goals_for: gf, goals_against: ga}]}} =
             ask(d, "statistics", team: "Palmeiras-SP", season: 2023, group_by: "competition")

    assert gf > ga

    assert hd(ask(d, "standings", season: 2019, competition: "serie a", sort: "goals").items).team ==
             "flamengo"

    assert hd(ask(d, "matches", sort: "margin").items)
           |> then(&(abs(&1.home_goal - &1.away_goal) >= 7))
  end

  test "final stages", %{data: d} do
    assert ask(d, "matches", competition: "Copa do Brasil", stage: "final").total == 24

    assert ask(d, "matches", competition: "Copa Libertadores", stage: "final", season: 2018).total ==
             2
  end

  test "players ranked, joined and paginated", %{data: d} do
    assert [%{"Name" => "Neymar Jr", "Dribbling" => "96"}] =
             ask(d, "players",
               nationality: "Brazil",
               position: "forward",
               limit: 1,
               details: true
             ).items

    assert [%{"Club" => "Grêmio", "club_record" => [%{played: 38}]}] =
             ask(d, "players",
               club: "Gremio",
               limit: 1,
               include_record: true,
               competition: "Serie A",
               season: 2019
             ).items

    assert ask(d, "players", name: "Neymar", offset: 1).items == []
  end

  test "MCP handshake, discovery, calls and errors", %{data: d} do
    call = fn method, p ->
      Server.handle(d, JSON.encode!(%{jsonrpc: "2.0", id: 1, method: method, params: p}))
    end

    assert call.("initialize", %{}).result.capabilities.tools == %{}
    assert length(call.("tools/list", %{}).result.tools) == 4
    assert call.("tools/call", %{name: "matches", arguments: %{limit: -1}}).error.code == -32602

    assert call.("tools/call", %{
             name: "statistics",
             arguments: %{competition: "Brasileirão", season: 2019}
           }).result.content
           |> hd()
           |> Map.fetch!(:text)
           |> JSON.decode!()
           |> get_in(["all", "played"]) == 380

    assert Server.handle(d, "bad").error.code == -32700
    assert Server.handle(d, ~s({"jsonrpc":"2.0","method":"notifications/initialized"})) == nil
  end
end
