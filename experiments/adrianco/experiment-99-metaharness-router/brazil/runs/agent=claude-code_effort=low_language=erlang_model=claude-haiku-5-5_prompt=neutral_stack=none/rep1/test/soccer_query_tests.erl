%%% @doc Behaviour tests for the query layer, run against the small fixture
%%% datasets in test/fixtures. Expected values are worked out by hand from
%%% the fixture rows (see comments on each scenario).
-module(soccer_query_tests).

-include_lib("eunit/include/eunit.hrl").

db_test_() ->
    {setup,
     fun soccer_test_support:fixture_db/0,
     fun(_) -> ok end,
     fun(Db) ->
             [matches_scenarios(Db), team_scenarios(Db), standings_scenarios(Db),
              stats_scenarios(Db), player_scenarios(Db)]
     end}.

matches_scenarios(Db) ->
    {"Match queries",
     [
      {"Given the fixtures, When searching Flamengo vs Fluminense, Then both Brasileirão meetings are found",
       fun() ->
               R = soccer_query:search_matches(Db, #{team => <<"Flamengo">>, opponent => <<"Fluminense">>}),
               ?assertEqual(2, maps:get(total, R)),
               [First | _] = maps:get(matches, R),
               ?assertEqual(<<"2023-09-03">>, maps:get(date, First)),
               ?assertEqual(<<"2-1">>, maps:get(score, First))
       end},
      {"Given a date range, When searching, Then only matches inside the range are returned",
       fun() ->
               R = soccer_query:search_matches(Db, #{date_from => <<"2023-06-01">>,
                                                    date_to => <<"2023-09-30">>}),
               ?assertEqual(4, maps:get(total, R))
       end},
      {"Given a competition, When searching, Then only that competition is returned",
       fun() ->
               R = soccer_query:search_matches(Db, #{competition => <<"Copa do Brasil">>,
                                                    season => 2023}),
               ?assertEqual(4, maps:get(total, R))
       end},
      {"Given a result limit, When searching, Then only that many matches are shown but the total is reported",
       fun() ->
               R = soccer_query:search_matches(Db, #{team => <<"Flamengo">>, limit => 1}),
               ?assertEqual(1, maps:get(returned, R)),
               ?assert(maps:get(total, R) > 1)
       end},
      {"Given a team with a historical duplicate, When searching a season, Then the duplicated game counts once",
       fun() ->
               R = soccer_query:search_matches(Db, #{team => <<"Flamengo">>, season => 2012}),
               ?assertEqual(1, maps:get(total, R))
       end},
      {"Given the 'Serie A' rows in the extended file, When searching Santos 2023, Then they are excluded",
       fun() ->
               R = soccer_query:search_matches(Db, #{team => <<"Santos">>, season => 2023}),
               ?assertEqual(1, maps:get(total, R))
       end}
     ]}.

team_scenarios(Db) ->
    {"Team and head-to-head queries",
     [
      {"Given Flamengo's 2023 matches, When computing the record, Then W/D/L and goals are correct",
       fun() ->
               %% Fla 2-1 Flu (W), Flu 1-0 Fla (L), Fla 1-0 Cor (W),
               %% Sao Paulo 1-1 Fla (D), Fla 0-1 Sao Paulo (L)
               R = soccer_query:team_record(Db, <<"Flamengo">>, #{season => 2023}),
               ?assertEqual(5, maps:get(played, R)),
               ?assertEqual(2, maps:get(wins, R)),
               ?assertEqual(1, maps:get(draws, R)),
               ?assertEqual(2, maps:get(losses, R)),
               ?assertEqual(4, maps:get(goals_for, R)),
               ?assertEqual(4, maps:get(goals_against, R)),
               ?assertEqual(40.0, maps:get(win_rate_pct, R))
       end},
      {"Given home venue, When computing the record, Then only home games count",
       fun() ->
               R = soccer_query:team_record(Db, <<"Flamengo">>, #{season => 2023, venue => <<"home">>}),
               %% home: Fla 2-1 Flu (W), Fla 1-0 Cor (W), Fla 0-1 Sao Paulo (L)
               ?assertEqual(3, maps:get(played, R)),
               ?assertEqual(2, maps:get(wins, R))
       end},
      {"Given two teams, When computing head-to-head, Then results are from the first team's view",
       fun() ->
               R = soccer_query:head_to_head(Db, <<"Flamengo">>, <<"Fluminense">>, #{}),
               ?assertEqual(2, maps:get(played, R)),
               ?assertEqual(1, maps:get(a_wins, R)),
               ?assertEqual(1, maps:get(b_wins, R)),
               ?assertEqual(0, maps:get(draws, R)),
               ?assertEqual(<<"Flamengo">>, maps:get(team_a, R)),
               ?assertEqual(<<"Fluminense">>, maps:get(team_b, R))
       end},
      {"Given a team that never met the other, When computing head-to-head, Then zero games are reported",
       fun() ->
               R = soccer_query:head_to_head(Db, <<"Flamengo">>, <<"Santos">>, #{}),
               ?assertEqual(0, maps:get(played, R))
       end}
     ]}.

standings_scenarios(Db) ->
    {"Competition standings",
     [
      {"Given the 2023 Brasileirão results, When building the table, Then points and ordering are correct",
       fun() ->
               R = soccer_query:standings(Db, #{competition => <<"Brasileirão"/utf8>>, season => 2023}),
               Table = maps:get(table, R),
               ?assertEqual(4, length(Table)),
               [First, Second | _] = Table,
               %% Flamengo and Fluminense both 3 pts, GD 0, GF 2: alphabetical tie-break
               ?assertEqual(<<"Flamengo">>, maps:get(team, First)),
               ?assertEqual(3, maps:get(points, First)),
               ?assertEqual(1, maps:get(position, First)),
               ?assertEqual(<<"Fluminense">>, maps:get(team, Second))
       end}
     ]}.

stats_scenarios(Db) ->
    {"Aggregate statistics",
     [
      {"Given the 2023 Brasileirão, When computing league stats, Then goals, averages and home win rate are correct",
       fun() ->
               R = soccer_query:league_stats(Db, #{competition => <<"Brasileirão"/utf8>>, season => 2023}),
               %% 3 matches, 8 goals in total, home wins 2 of 3, 1 draw
               ?assertEqual(3, maps:get(matches, R)),
               ?assertEqual(8, maps:get(total_goals, R)),
               ?assertEqual(2.67, maps:get(avg_goals_per_match, R)),
               ?assertEqual(66.7, maps:get(home_win_pct, R)),
               ?assertEqual(33.3, maps:get(draw_pct, R)),
               ?assertEqual(0.0, maps:get(away_win_pct, R))
       end},
      {"Given no matches in scope, When computing league stats, Then zeros are returned without errors",
       fun() ->
               R = soccer_query:league_stats(Db, #{competition => <<"Copa Libertadores">>, season => 1999}),
               ?assertEqual(0, maps:get(matches, R)),
               ?assertEqual(0.0, maps:get(avg_goals_per_match, R))
       end}
     ]}.

player_scenarios(Db) ->
    {"Player queries",
     [
      {"Given Brazilian players rated 80+, When searching, Then they are returned best first",
       fun() ->
               R = soccer_query:search_players(Db, #{nationality => <<"Brazil">>, min_overall => 80}),
               ?assertEqual(3, maps:get(total, R)),
               [Best | _] = maps:get(players, R),
               ?assertEqual(<<"Neymar Jr">>, maps:get(name, Best))
       end},
      {"Given a club name, When searching, Then players at that club are found by whole word",
       fun() ->
               R = soccer_query:search_players(Db, #{club => <<"Flamengo">>}),
               ?assertEqual(1, maps:get(total, R)),
               [P] = maps:get(players, R),
               ?assertEqual(<<"Gabriel Barbosa">>, maps:get(name, P))
       end},
      {"Given the position group 'forward', When searching, Then strikers and wingers are included",
       fun() ->
               R = soccer_query:search_players(Db, #{position => <<"forward">>}),
               Names = [maps:get(name, P) || P <- maps:get(players, R)],
               ?assertEqual(4, maps:get(total, R)),
               ?assert(lists:member(<<"Neymar Jr">>, Names)),
               ?assert(lists:member(<<"Calleri">>, Names))
       end},
      {"Given a partial name, When searching, Then it matches case- and accent-insensitively",
       fun() ->
               R = soccer_query:search_players(Db, #{name => <<"ALISSON">>}),
               ?assertEqual(1, maps:get(total, R))
       end},
      {"Given a club with an accent, When searching without it, Then it is found",
       fun() ->
               R = soccer_query:search_players(Db, #{club => <<"Sao Paulo">>}),
               ?assertEqual(1, maps:get(total, R))
       end}
     ]}.
