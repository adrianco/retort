%%% @doc Integration checks against the real Kaggle datasets in data/kaggle.
%%% These prove that every provided file loads, that overlapping sources are
%%% merged, and that the spec's own example numbers come out right.
-module(soccer_dataset_tests).

-include_lib("eunit/include/eunit.hrl").

real_data_test_() ->
    {setup,
     fun() ->
             {T, {ok, Db}} = timer:tc(fun() -> soccer_data:load(soccer_test_support:real_data_dir()) end),
             {T, Db}
     end,
     fun(_) -> ok end,
     fun({LoadMicros, Db}) ->
             [
              {"Given the Kaggle folder, When loaded, Then all six CSV files contribute rows",
               fun() ->
                       Sources = lists:usort([maps:get(source, M) || M <- maps:get(matches, Db)]),
                       ?assertEqual([<<"brasileirao">>, <<"cup">>, <<"extended">>,
                                     <<"historical">>, <<"libertadores">>], Sources),
                       ?assert(length(maps:get(players, Db)) >= 18000)
               end},
              {"Given the dataset is loaded, When timed, Then loading finishes well inside the query budget",
               ?_assert(LoadMicros < 30000000)},
              {"Given the 2019 Brasileirão, When counted, Then the overlapping files give exactly 380 matches",
               fun() ->
                       R = soccer_query:search_matches(Db, #{competition => <<"Brasileirão"/utf8>>, season => 2019,
                                                            limit => 100}),
                       ?assertEqual(380, maps:get(total, R))
               end},
              {"Given the 2019 table, When read, Then Flamengo's 90 points (28W 6D 4L) match the spec example",
               fun() ->
                       R = soccer_query:standings(Db, #{competition => <<"Brasileirão"/utf8>>, season => 2019}),
                       [Top | _] = maps:get(table, R),
                       ?assertEqual(<<"Flamengo">>, maps:get(team, Top)),
                       ?assertEqual(90, maps:get(points, Top)),
                       ?assertEqual(28, maps:get(wins, Top)),
                       ?assertEqual(6, maps:get(draws, Top)),
                       ?assertEqual(4, maps:get(losses, Top))
               end},
              {"Given Atlético-MG and Atlético-PR, When the 2019 table is built, Then they stay separate clubs",
               fun() ->
                       R = soccer_query:standings(Db, #{competition => <<"Brasileirão"/utf8>>, season => 2019}),
                       Atletico = [Row || Row <- maps:get(table, R),
                                          maps:get(team, Row) =:= <<"Atletico">>],
                       ?assertEqual(2, length(Atletico))
               end},
              {"Given Flamengo vs Fluminense, When searched across the data, Then there are many meetings",
               fun() ->
                       R = soccer_query:head_to_head(Db, <<"Flamengo">>, <<"Fluminense">>, #{}),
                       ?assert(maps:get(played, R) >= 20)
               end},
              {"Given all Brasileirão rows, When league stats are computed, Then the query finishes in budget",
               fun() ->
                       {Micros, R} = timer:tc(fun() ->
                                                      soccer_query:league_stats(Db, #{competition => <<"Brasileirão"/utf8>>})
                                              end),
                       ?assert(maps:get(matches, R) > 4000),
                       ?assert(Micros < 5000000)
               end},
              {"Given Brazilian players at Brazilian clubs, When searched, Then results are returned",
               fun() ->
                       R = soccer_query:search_players(Db, #{nationality => <<"Brazil">>, min_overall => 75}),
                       ?assert(maps:get(total, R) > 0)
               end}
             ]
     end}.
