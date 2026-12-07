-module(soccer_tests).
-include_lib("eunit/include/eunit.hrl").

csv_test() ->
    ?assertEqual([[<<"name">>, <<"note">>, <<"end">>],
                  [<<"São Paulo"/utf8>>, <<"a, \"quoted\"\nline">>, <<>>]],
                 soccer_data:csv(<<239,187,191, "name,note,end\r\nSão Paulo,\"a, \"\"quoted\"\"\nline\","/utf8>>)),
    ?assertEqual(null, soccer_data:date(<<"29/02/2023">>)),
    ?assertEqual(<<"2003-03-29">>, soccer_data:date(<<"29/03/2003">>)).

queries_test_() ->
    {setup, fun() -> soccer_data:load("data/kaggle") end,
     fun(Data) ->
         [{Title, fun() -> Test(Data) end} || {Title, Test} <- scenarios()]
     end}.

scenarios() ->
    [
     {"All six datasets are loaded and queryable", fun source_coverage/1},
     {"Show Flamengo vs Fluminense across competitions", fun derby_matches/1},
     {"When did Flamengo last play Corinthians and what was the score?", fun latest/1},
     {"What games did Palmeiras play in 2023?", fun palmeiras_2023/1},
     {"Which matches took place on 29 March 2003?", fun dates/1},
     {"Find all Copa do Brasil finals", fun cup_finals/1},
     {"What was Corinthians' home record in 2022?", fun home_record/1},
     {"Compare Palmeiras and Santos head-to-head", fun head_to_head/1},
     {"Show the 2018 Copa Libertadores knockout bracket", fun bracket/1},
     {"Who led the 2019 Brasileirão?", fun champion/1},
     {"Who finished in the bottom four in 2020?", fun relegation/1},
     {"How complete is the 2023 league table?", fun incomplete/1},
     {"Which team scored the most 2019 Serie A goals?", fun top_scoring_team/1},
     {"What's the average goals per match in Serie A?", fun average_goals/1},
     {"Which team has the best away record in 2019?", fun away_record/1},
     {"Show the biggest victories in the dataset", fun biggest_wins/1},
     {"Show all derbies in 2023", fun derbies/1},
     {"Which competitions did Palmeiras play in?", fun competitions/1},
     {"Compare the 2018 and 2019 seasons", fun trends/1},
     {"Who is Gabriel Barbosa?", fun player_lookup/1},
     {"Who are the top Brazilian players?", fun brazilian_players/1},
     {"Which players in the snapshot belong to Flamengo?", fun flamengo_players/1},
     {"Find forwards from São Paulo FC", fun sao_paulo_players/1},
     {"Find Brazilian players at Brazilian clubs", fun domestic_players/1},
     {"Cross-reference Santos's roster and match record", fun profile/1},
     {"Compare counts and page through results without repeats", fun pagination/1},
     {"Keep ambiguous teams distinct and normalize full names", fun aliases/1},
     {"Reply to MCP initialization, discovery, and calls", fun protocol/1},
     {"Handle malformed requests and invalid tool arguments", fun errors/1}
    ].

query(Data, Tool, Args) ->
    {Time, {ok, Result}} = timer:tc(soccer_query, run, [Tool, Args, Data]),
    Budget = case lists:member(Tool, [<<"find_matches">>, <<"find_players">>]) of
        true -> 2000000;
        false -> 5000000
    end,
    ?assert(Time < Budget),
    Result.

match_query(Data, Args) -> query(Data, <<"find_matches">>, Args).
player_query(Data, Args) -> query(Data, <<"find_players">>, Args).
stats(Data, Args) -> query(Data, <<"match_stats">>, Args).
team_stats(Data, Args) -> query(Data, <<"team_stats">>, Args).
standings(Data, Season) -> query(Data, <<"standings">>, #{<<"season">> => Season}).

source_coverage(Data) ->
    #{source_rows := Counts} = query(Data, <<"dataset_info">>, #{}),
    ?assertEqual(6, map_size(Counts)),
    [begin
         #{total := Total, matches := [Match]} = match_query(Data, #{<<"source">> => File, <<"limit">> => 1}),
         ?assertEqual(maps:get(File, Counts), Total),
         ?assertEqual([File], maps:get(sources, Match))
     end || File <- maps:keys(Counts), File =/= <<"fifa_data.csv">>],
    ?assertMatch(#{total := 18207}, player_query(Data, #{<<"limit">> => 1})),
    ?assertMatch(#{matches := [#{statistics := #{<<"total_corners">> := _}}]},
        match_query(Data, #{<<"source">> => <<"BR-Football-Dataset.csv">>, <<"limit">> => 1})).

derby_matches(Data) ->
    #{matches := Matches, head_to_head := #{matches := Played}, total := Total} =
        match_query(Data, #{<<"team">> => <<"Flamengo-RJ">>, <<"opponent">> => <<"Fluminense">>}),
    ?assert(Total >= Played andalso Played > 10),
    ?assert(lists:all(fun(#{date := D, home_goals := H, away_goals := A, competition := C}) ->
        is_binary(D) andalso is_integer(H) andalso is_integer(A) andalso is_binary(C)
    end, Matches)).

latest(Data) ->
    Filters = #{<<"team">> => <<"Flamengo">>, <<"opponent">> => <<"Sport Club Corinthians Paulista">>},
    #{matches := [#{date := D1, home_goals := H, away_goals := A}, #{date := D2}]} =
        match_query(Data, Filters#{<<"limit">> => 2}),
    ?assert(D1 > D2 andalso is_integer(H) andalso is_integer(A)).

palmeiras_2023(Data) ->
    #{total := N, matches := Matches} = match_query(Data, #{<<"team">> => <<"Palmeiras">>, <<"season">> => 2023}),
    ?assert(N >= 38),
    ?assert(lists:all(fun(#{season := Y}) -> Y =:= 2023 end, Matches)).

dates(Data) ->
    Args = #{<<"from_date">> => <<"29/03/2003">>, <<"to_date">> => <<"2003-03-29">>},
    ?assertMatch(#{matches := [#{date := <<"2003-03-29">>, stadium := _} | _]}, match_query(Data, Args)).

cup_finals(Data) ->
    Args = #{<<"competition">> => <<"Copa do Brasil">>, <<"stage">> => <<"finals">>, <<"limit">> => 50},
    #{matches := Matches, total := N} = match_query(Data, Args),
    ?assertEqual(24, N),
    ?assertMatch([#{season := 2023, stage := <<"final">>} | _], Matches).

home_record(Data) ->
    Args = #{<<"team">> => <<"Corinthians">>, <<"competition">> => <<"Brasileirão"/utf8>>,
             <<"season">> => 2022, <<"venue">> => <<"home">>},
    #{matches := 19, wins := W, losses := L, draws := D, home := #{matches := 19},
      away := #{matches := 0}, goals_for := Goals} = team_stats(Data, Args),
    ?assertEqual(19, W + L + D),
    ?assert(Goals > 0).

head_to_head(Data) ->
    Args = #{<<"team">> => <<"Palmeiras">>, <<"opponent">> => <<"Santos">>},
    #{wins := W, losses := L, draws := D} = team_stats(Data, Args),
    ?assertMatch(#{wins := L, losses := W, draws := D},
                 team_stats(Data, Args#{<<"team">> => <<"Santos">>, <<"opponent">> => <<"Palmeiras">>})).

bracket(Data) ->
    #{matches := Matches, total := 2} = match_query(Data,
        #{<<"competition">> => <<"Copa Libertadores">>, <<"season">> => 2018, <<"stage">> => <<"final">>}),
    ?assertMatch([#{home := <<"river plate">>, away := <<"boca juniors">>} | _], Matches),
    ?assertMatch(#{total := 8}, match_query(Data,
        #{<<"competition">> => <<"Libertadores">>, <<"season">> => 2018, <<"stage">> => <<"quarterfinals">>})).

champion(Data) ->
    ?assertMatch(#{complete_round_robin := true, completed := 380,
                   table := [#{team := <<"flamengo">>, points := 90, wins := 28, draws := 6, losses := 4} | _]},
                 standings(Data, 2019)).

relegation(Data) ->
    ?assertMatch(#{complete_round_robin := true, relegation_candidates :=
                   [<<"vasco da gama">>, <<"goias">>, <<"coritiba">>, <<"botafogo">>]}, standings(Data, 2020)).

incomplete(Data) ->
    ?assertMatch(#{complete_round_robin := false, completed := 377, relegation_candidates := []},
                 standings(Data, 2023)).

top_scoring_team(Data) ->
    ?assertMatch(#{ranking := #{teams := [#{team := <<"flamengo">>, goals_for := 86}]}},
                 stats(Data, #{<<"competition">> => <<"Serie A">>, <<"season">> => 2019,
                               <<"rank_by">> => <<"goals_for">>, <<"limit">> => 1})).

average_goals(Data) ->
    #{completed := N, goals := G, goals_per_match := Avg, home_wins := H,
      away_wins := A, draws := D} = stats(Data, #{<<"competition">> => <<"Serie A">>}),
    ?assertEqual(G / N, Avg),
    ?assertEqual(N, H + A + D).

away_record(Data) ->
    #{ranking := #{teams := [#{matches := 19, win_rate := First}, #{win_rate := Second}]}} =
        stats(Data, #{<<"competition">> => <<"Serie A">>, <<"season">> => 2019,
                      <<"venue">> => <<"away">>, <<"rank_by">> => <<"win_rate">>, <<"limit">> => 2}),
    ?assert(First >= Second).

biggest_wins(Data) ->
    #{matches := Matches} = match_query(Data, #{<<"sort">> => <<"margin">>, <<"limit">> => 5}),
    Margins = [abs(H - A) || #{home_goals := H, away_goals := A} <- Matches],
    ?assertEqual(lists:reverse(lists:sort(Margins)), Margins),
    ?assert(hd(Margins) >= 8).

derbies(Data) ->
    #{total := N, matches := Matches} = match_query(Data, #{<<"derbies">> => true, <<"season">> => 2023}),
    ?assert(N > 10),
    ?assert(lists:all(fun(#{season := Y}) -> Y =:= 2023 end, Matches)).

competitions(Data) ->
    #{by_competition := Groups} = team_stats(Data, #{<<"team">> => <<"Palmeiras">>}),
    ?assertEqual([<<"copa do brasil">>, <<"libertadores">>, <<"serie a">>], [C || #{competition := C} <- Groups]).

trends(Data) ->
    #{by_season := Seasons} = stats(Data, #{<<"competition">> => <<"Serie A">>,
        <<"from_date">> => <<"2018-01-01">>, <<"to_date">> => <<"2019-12-31">>}),
    ?assertMatch([#{season := 2018, stats := #{completed := 380}},
                  #{season := 2019, stats := #{completed := 380}}], Seasons).

player_lookup(Data) ->
    ?assertMatch(#{total := 1, players := [#{id := 208141, attributes := #{<<"Finishing">> := _}}]},
                 player_query(Data, #{<<"name">> => <<"Gabriel Barbosa">>})).

brazilian_players(Data) ->
    #{total := Total, players := [#{name := <<"Neymar Jr">>, nationality := <<"Brazil">>,
                                    overall := 92} | _]} =
        player_query(Data, #{<<"nationality">> => <<"Brazilian">>, <<"limit">> => 5}),
    ?assert(Total > 500).

flamengo_players(Data) ->
    ?assertMatch(#{total := 0}, player_query(Data, #{<<"club">> => <<"Flamengo">>})).

sao_paulo_players(Data) ->
    ?assertMatch(#{total := 0},
                 player_query(Data, #{<<"club">> => <<"São Paulo FC"/utf8>>, <<"position">> => <<"forward">>})),
    #{players := Players} = player_query(Data, #{<<"club">> => <<"Santos">>, <<"position">> => <<"forward">>}),
    ?assert(Players =/= []),
    ?assert(lists:all(fun(#{position := P}) -> lists:member(P, [<<"ST">>, <<"CF">>, <<"LW">>, <<"RW">>,
                                                              <<"LF">>, <<"RF">>, <<"LS">>, <<"RS">>]) end, Players)).

domestic_players(Data) ->
    #{total := N, club_breakdown := Breakdown} =
        player_query(Data, #{<<"nationality">> => <<"Brazil">>, <<"brazilian_clubs">> => true}),
    ?assert(N > 0),
    ?assert(lists:any(fun(#{club := C, average_overall := Avg}) ->
        C =:= <<"Santos">> andalso Avg > 0
    end, Breakdown)).

profile(Data) ->
    #{team := <<"santos">>, roster := #{total := Players, players := [#{club := <<"Santos">>} | _]},
      match_record := #{matches := 38}} = query(Data, <<"club_profile">>,
        #{<<"team">> => <<"Santos FC">>, <<"competition">> => <<"Serie A">>, <<"season">> => 2019}),
    ?assert(Players > 0).

pagination(Data) ->
    Args = #{<<"team">> => <<"Flamengo">>, <<"limit">> => 1},
    #{total := N, matches := [First], next_offset := Next} = match_query(Data, Args),
    #{total := N, matches := [Second]} = match_query(Data, Args#{<<"offset">> => Next}),
    ?assertNotEqual(First, Second),
    ?assertMatch(#{matches := [], total := N, next_offset := null},
                 match_query(Data, Args#{<<"offset">> => N + 1})).

aliases(Data) ->
    ?assertEqual(soccer_data:team(<<"Grêmio-RS"/utf8>>), soccer_data:team(<<"Gremio">>)),
    ?assertNotEqual(soccer_data:team(<<"Botafogo RJ">>), soccer_data:team(<<"Botafogo SP">>)),
    Total = maps:get(total, match_query(Data, #{<<"team">> => <<"São Paulo FC"/utf8>>})),
    ?assertMatch(#{total := Total}, match_query(Data, #{<<"team">> => <<"Sao Paulo-SP">>})).

rpc(Method, Params, Data) ->
    Request = #{jsonrpc => <<"2.0">>, id => 42, method => Method, params => Params},
    Reply = soccer_mcp:handle_line(iolist_to_binary(json:encode(Request)), Data),
    _ = iolist_to_binary(json:encode(Reply)),
    Reply.

protocol(Data) ->
    ?assertMatch(#{id := 42, result := #{capabilities := #{tools := #{}}, protocolVersion := <<"2025-06-18">>}},
                 rpc(<<"initialize">>, #{protocolVersion => <<"2025-06-18">>}, Data)),
    ?assertEqual(none, soccer_mcp:handle_line(
        <<"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}">>, Data)),
    #{result := #{tools := Tools}} = rpc(<<"tools/list">>, #{}, Data),
    ?assertEqual(7, length(Tools)),
    #{id := 42, result := #{content := [#{type := <<"text">>, text := Text}], isError := false}} =
        rpc(<<"tools/call">>, #{name => <<"find_matches">>, arguments =>
            #{team => <<"São Paulo"/utf8>>, season => 2023, limit => 1}}, Data),
    ?assertMatch(#{<<"matches">> := [_]}, json:decode(Text)).

errors(Data) ->
    ?assertMatch(#{error := #{code := -32700}}, soccer_mcp:handle_line(<<"{">>, Data)),
    ?assertMatch(#{id := 42, error := #{code := -32601}}, rpc(<<"unknown">>, #{}, Data)),
    ?assertMatch(#{result := #{isError := true}}, rpc(<<"tools/call">>,
        #{name => <<"find_matches">>, arguments => #{from_date => <<"2023-02-29">>}}, Data)),
    ?assertMatch(#{result := #{isError := true}},
                 rpc(<<"tools/call">>, #{name => <<"standings">>, arguments => #{}}, Data)).
