"""Scenarios: match, team, standings, statistics and player queries."""

from datetime import date

import pytest

from soccer_mcp.dataset import UnknownEntityError


def test_given_two_teams_when_searching_matches_then_both_directions_returned(ds):
    matches = ds.search_matches(team="Flamengo", opponent="Fluminense", competition="Brasileirão")
    assert [m.date for m in matches] == [date(2023, 9, 3), date(2023, 5, 28)]
    assert all({m.home, m.away} == {"Flamengo", "Fluminense"} for m in matches)


def test_given_venue_home_when_searching_then_only_home_games_returned(ds):
    matches = ds.search_matches(team="Corinthians", season=2022, venue="home")
    assert {m.home for m in matches} == {"Corinthians"}
    assert len(matches) == 3


def test_given_date_range_when_searching_then_only_matches_inside_range(ds):
    matches = ds.search_matches(start=date(2019, 1, 1), end=date(2019, 12, 31))
    assert matches and all(m.season == 2019 for m in matches)


def test_given_unknown_team_when_searching_then_unknown_entity_error(ds):
    with pytest.raises(UnknownEntityError):
        ds.search_matches(team="Nonexistent FC")


def test_given_accented_name_when_resolved_then_unaccented_spelling_matches(ds):
    matches = ds.search_matches(team="Sao Paulo", competition="Copa do Brasil")
    assert len(matches) == 1 and matches[0].season == 2023


def test_given_state_suffixed_name_when_resolved_then_team_found(ds):
    assert ds.team_record("Palmeiras-SP", season=2023).matches == 1


def test_given_team_in_season_when_record_requested_then_wins_draws_goals_correct(ds):
    record = ds.team_record("Palmeiras", season=2023)
    assert (record.wins, record.draws, record.losses) == (0, 1, 0)
    assert (record.goals_for, record.goals_against) == (2, 2)


def test_given_home_record_when_computed_then_win_rate_percentage(ds):
    # Corinthians home 2022: 3-0 Santos (W), 1-0 Flamengo (W), 0-1 Palmeiras (L)
    record = ds.team_record("Corinthians", season=2022, venue="home")
    assert record.matches == 3 and record.wins == 2 and record.losses == 1
    assert record.win_rate == 66.7


def test_given_away_record_when_computed_then_only_away_games_counted(ds):
    # Palmeiras away 2022: 1-0 at Corinthians (W); Corinthians never play away in 2022
    record = ds.team_record("Palmeiras", season=2022, venue="away")
    assert record.matches == 1 and record.wins == 1 and record.win_rate == 100.0
    assert ds.team_record("Corinthians", season=2022, venue="away").matches == 0


def test_given_no_matches_when_record_requested_then_zero_record(ds):
    record = ds.team_record("Flamengo", season=1999)
    assert record.matches == 0 and record.win_rate == 0.0


def test_given_two_teams_when_head_to_head_then_tally_correct(ds):
    h2h = ds.head_to_head("Flamengo", "Fluminense", competition="Brasileirão")
    assert (h2h.a_wins, h2h.draws, h2h.b_wins) == (1, 0, 1)
    assert len(h2h.matches) == 2


def test_given_same_team_twice_when_head_to_head_then_value_error(ds):
    with pytest.raises(ValueError):
        ds.head_to_head("Flamengo", "Flamengo-RJ")


def test_given_2019_matches_when_standings_calculated_then_points_and_order_correct(ds):
    rows = ds.standings("Brasileirão", 2019)
    assert [(r.team, r.points) for r in rows] == [("Flamengo", 6), ("Santos", 1), ("Palmeiras", 1)]
    assert [r.position for r in rows] == [1, 2, 3]


def test_given_season_stats_when_requested_then_average_goals_and_rates(ds):
    stats = ds.season_stats(season=2019, competition="Brasileirão")
    assert stats["matches"] == 3
    assert stats["goals"] == 3 + 2 + 3
    assert stats["goals_per_match"] == round(8 / 3, 2)
    assert stats["home_win_pct"] == 66.7 and stats["draw_pct"] == 33.3


def test_given_margin_ties_when_biggest_requested_then_newest_first(ds):
    # Two 3-goal margins exist (Corinthians 3-0 Santos 2022, Flamengo 3-0 Palmeiras 2019)
    top_two = ds.biggest_wins(limit=2)
    assert [abs(m.home_goals - m.away_goals) for m in top_two] == [3, 3]
    assert (top_two[0].home, top_two[0].away) == ("Corinthians", "Santos")


def test_given_home_venue_when_ranking_then_teams_sorted_by_win_rate(ds):
    ranking = ds.rank_teams(venue="home", min_matches=2)
    rates = [r.win_rate for r in ranking]
    assert rates == sorted(rates, reverse=True)
    # Flamengo and Corinthians both 100% at home; Flamengo has more wins
    assert ranking[0].team == "Flamengo" and ranking[0].win_rate == 100.0


def test_given_name_when_searching_players_then_matching_player_returned(ds):
    players = ds.search_players(name="Gabriel Barbosa")
    assert [p.club for p in players] == ["CR Flamengo"]


def test_given_nationality_when_searching_players_then_sorted_by_overall(ds):
    players = ds.search_players(nationality="Brazil")
    overalls = [p.overall for p in players]
    assert overalls == sorted(overalls, reverse=True)
    assert players[0].name == "Neymar Jr"


def test_given_club_word_when_searching_players_then_club_matched_by_word(ds):
    players = ds.search_players(club="São Paulo")
    assert {p.name for p in players} == {"Diego Ribas", "Rodrigo Caio"}


def test_given_position_group_when_searching_then_group_members_returned(ds):
    players = ds.search_players(position="forward")
    assert {p.position for p in players} <= {"ST", "CF", "LF", "RF", "LW", "RW", "LS", "RS"}
    assert "Gabriel Barbosa" in {p.name for p in players}


def test_given_min_overall_when_searching_then_threshold_applied(ds):
    players = ds.search_players(min_overall=89)
    assert all(p.overall >= 89 for p in players)


def test_given_brazilian_players_when_grouped_by_club_then_counts_and_averages(ds):
    rows = ds.players_by_club(nationality="Brazil")
    sao_paulo = next(r for r in rows if r["club"] == "São Paulo FC")
    assert sao_paulo["players"] == 2
    assert sao_paulo["avg_overall"] == 76.5


def test_given_invalid_sort_when_searching_players_then_value_error(ds):
    with pytest.raises(ValueError):
        ds.search_players(sort_by="height")


def test_given_knockout_competition_when_finals_requested_then_last_round_returned(ds):
    finals = ds.finals("Copa do Brasil", season=2019)
    assert len(finals) == 1 and (finals[0].home, finals[0].away) == ("Flamengo", "Athletico")


def test_given_league_when_finals_requested_then_value_error(ds):
    with pytest.raises(ValueError):
        ds.finals("Brasileirão")


def test_given_same_base_name_in_two_states_when_resolved_then_clubs_kept_apart():
    from datetime import date as d

    from soccer_mcp.dataset import Dataset
    from soccer_mcp.loaders import Match, assign_team_ids

    def game(day, home, home_state, away, away_state):
        return Match(d(2020, 1, day), "Brasileirão", 2020, home, away, 1, 0, "Round 1", "brasileirao",
                     home_state=home_state, away_state=away_state)

    matches = assign_team_ids([
        game(1, "Atletico", "MG", "Santos", "SP"),
        game(2, "Atletico", "PR", "Bahia", "BA"),
        game(3, "Atletico", "PR", "Vasco", "RJ"),
    ])
    small = Dataset(matches, [])
    mg = small.resolve_team("Atletico-MG")
    pr = small.resolve_team("Atletico-PR")
    assert mg != pr
    assert small.team_record("Atletico-PR").matches == 2
    assert small.team_record("Atletico-MG").matches == 1
    assert small.team_name(pr) == "Atletico"  # the most common state keeps the bare name
    assert small.team_name(mg) == "Atletico-MG"


def test_given_initial_and_surname_when_searching_players_then_match_found(ds):
    assert [p.name for p in ds.search_players(name="Rodrigo Caio")] == ["Rodrigo Caio"]
    assert [p.name for p in ds.search_players(name="Diego Ribas")] == ["Diego Ribas"]
    assert [p.name for p in ds.search_players(name="Neymar Silva")] == []
