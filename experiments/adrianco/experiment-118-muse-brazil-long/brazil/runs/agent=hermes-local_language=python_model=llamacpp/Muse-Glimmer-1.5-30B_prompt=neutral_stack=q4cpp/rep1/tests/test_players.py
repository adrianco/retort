"""Feature: Player Queries

Scenario: Search players by name
Scenario: Top Brazilian players
Scenario: Players by club (including a club absent from the FIFA file)
Scenario: Players by position group
"""
from brazil_soccer import queries as q


def test_search_player_by_name(data):
    res = q.search_players(data, name="Neymar")
    assert res["count"] == 1
    assert res["players"][0]["name"] == "Neymar Jr"
    assert res["players"][0]["overall"] == 92
    assert res["players"][0]["nationality"] == "Brazil"


def test_top_brazilian_players(data):
    res = q.top_players(data, nationality="Brazil", limit=5)
    assert res["players"][0]["name"] == "Neymar Jr"
    assert all(p["nationality"] == "Brazil" for p in res["players"])
    assert [p["overall"] for p in res["players"]] == sorted(
        (p["overall"] for p in res["players"]), reverse=True)


def test_brazilian_players_count(data):
    assert q.search_players(data, nationality="Brazil")["count"] == 827


def test_players_by_club_gremio(data):
    res = q.search_players(data, club="Grêmio")
    assert res["count"] == 20
    assert all("Grêmio" in p["club"] for p in res["players"])


def test_flamengo_has_no_fifa_players_in_dataset(data):
    # The FIFA file tops out at 20 players per Brazilian club and includes
    # no Flamengo squad; the honest answer is zero, not an error.
    assert q.search_players(data, club="Flamengo")["count"] == 0


def test_forwards_at_gremio(data):
    res = q.players_by_position_group(data, "Grêmio", "forwards")
    assert res["count"] > 0
    assert all(p["position"] in {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"}
               for p in res["players"])


def test_min_overall_filter(data):
    res = q.search_players(data, nationality="Brazil", min_overall=90)
    assert res["count"] >= 1
    assert all(p["overall"] >= 90 for p in res["players"])
