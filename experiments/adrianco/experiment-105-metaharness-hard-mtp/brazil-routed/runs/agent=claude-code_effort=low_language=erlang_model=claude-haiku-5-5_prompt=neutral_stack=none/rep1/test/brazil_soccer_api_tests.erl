%% Context: BDD-style integration tests against the real Kaggle CSVs in data/kaggle.
%% Scenarios cover match, team, player, competition and statistics queries plus the
%% MCP JSON-RPC surface. The dataset is loaded once for the whole suite.
-module(brazil_soccer_api_tests).
-include_lib("eunit/include/eunit.hrl").
-include("brazil_soccer.hrl").

api_test_() ->
    {setup,
     fun setup/0,
     fun(_) -> ok end,
     [{"Feature: match queries", match_tests()},
      {"Feature: team queries", team_tests()},
      {"Feature: competition queries", competition_tests()},
      {"Feature: player queries", player_tests()},
      {"Feature: statistics", stats_tests()},
      {"Feature: MCP protocol", protocol_tests()}]}.

setup() ->
    {ok, _} = brazil_soccer_data:load(brazil_soccer_data:default_dir()),
    ok.

match_tests() ->
    [{"Given the data is loaded, When searching Flamengo vs Fluminense, Then only that fixture is returned",
      fun() ->
          {ok, #{total := Total, matches := Ms}} =
              brazil_soccer_query:find_matches(#{team => <<"Flamengo">>,
                                                 opponent => <<"Fluminense">>, limit => 500}),
          ?assert(Total > 0),
          [?assert(involves(M, <<"flamengo">>, <<"fluminense">>)) || M <- Ms]
      end},
     {"Given matches exist, When searching by season, Then every result is from that season",
      fun() ->
          {ok, #{matches := Ms}} = brazil_soccer_query:find_matches(#{season => 2023, limit => 50}),
          ?assert(length(Ms) > 0),
          [?assertEqual(2023, M#match.season) || M <- Ms]
      end},
     {"Given a date range, When searching, Then results fall inside it",
      fun() ->
          {ok, #{matches := Ms}} = brazil_soccer_query:find_matches(
              #{date_from => <<"01/01/2023">>, date_to => <<"2023-03-31">>, limit => 200}),
          [?assert(M#match.date >= <<"2023-01-01">> andalso M#match.date =< <<"2023-03-31">>)
           || M <- Ms]
      end},
     {"Given an invalid date, When searching, Then a clear error is returned",
      fun() ->
          ?assertMatch({error, <<"Invalid date", _/binary>>},
                       brazil_soccer_query:find_matches(#{date_from => <<"soon">>}))
      end}].

team_tests() ->
    [{"Given Palmeiras in 2023, When requesting its record, Then wins+draws+losses equal matches",
      fun() ->
          {ok, R} = brazil_soccer_query:team_record(#{team => <<"Palmeiras">>, season => 2023}),
          ?assert(maps:get(played, R) > 0),
          ?assertEqual(maps:get(played, R),
                       maps:get(wins, R) + maps:get(draws, R) + maps:get(losses, R))
      end},
     {"Given an ambiguous name, When resolving, Then the candidates are reported",
      fun() ->
          {error, Msg} = brazil_soccer_query:team_record(#{team => <<"Atletico">>}),
          ?assertMatch(<<"Ambiguous team", _/binary>>, Msg)
      end},
     {"Given an explicit state, When resolving, Then that club is used",
      fun() ->
          {ok, R} = brazil_soccer_query:team_record(#{team => <<"Atletico-MG">>}),
          ?assertEqual(<<"Atletico (MG)">>, maps:get(team, R))
      end},
     {"Given two teams, When requesting head-to-head, Then records are consistent",
      fun() ->
          {ok, #{stats := S, matches := Ms}} =
              brazil_soccer_query:head_to_head(#{team => <<"Palmeiras">>,
                                                 opponent => <<"Santos">>, limit => 5}),
          ?assertEqual(maps:get(played, S),
                       maps:get(wins, S) + maps:get(draws, S) + maps:get(losses, S)),
          ?assert(length(Ms) =< 5),
          [?assert(involves(M, <<"palmeiras">>, <<"santos">>)) || M <- Ms]
      end},
     {"Given a team with a player squad, When profiling, Then squad and match record are combined",
      fun() ->
          {ok, R} = brazil_soccer_query:team_profile(#{team => <<"Corinthians">>}),
          ?assert(maps:get(played, maps:get(record, R)) > 0),
          ?assert(is_integer(maps:get(squad_size, R)))
      end}].

competition_tests() ->
    [{"Given the 2019 Brasileirão, When requesting standings, Then Flamengo is champion and points are consistent",
      fun() ->
          {ok, #{table := Table}} = brazil_soccer_query:standings(#{season => 2019}),
          {1, Champion} = hd(Table),
          %% Flamengo also has a Piauí namesake in the data, so the display carries the state.
          ?assertEqual(<<"Flamengo (RJ)">>, maps:get(team, Champion)),
          ?assertEqual(90, maps:get(points, Champion)),
          ?assertEqual(20, length(Table)),
          [?assertEqual(maps:get(points, Row),
                        3 * maps:get(wins, Row) + maps:get(draws, Row)) || {_, Row} <- Table]
      end},
     {"Given the Copa do Brasil, When searching by competition, Then only cup matches return",
      fun() ->
          {ok, #{matches := Ms}} = brazil_soccer_query:find_matches(
              #{competition => <<"Copa do Brasil">>, season => 2022, limit => 20}),
          ?assert(length(Ms) > 0),
          [?assertEqual(<<"copa_do_brasil">>, M#match.competition) || M <- Ms]
      end}].

player_tests() ->
    [{"Given the FIFA dataset, When searching Brazilian players, Then nationality matches",
      fun() ->
          {ok, #{total := T, players := Ps}} =
              brazil_soccer_query:search_players(#{nationality => <<"Brazil">>, limit => 10}),
          ?assert(T > 0),
          [?assertNotEqual(nomatch, binary:match(P#player.nationality, <<"Brazil">>)) || P <- Ps]
      end},
     {"Given a minimum overall, When searching, Then results are sorted by rating descending",
      fun() ->
          {ok, #{players := Ps}} =
              brazil_soccer_query:search_players(#{min_overall => 85, limit => 50}),
          Ratings = [P#player.overall || P <- Ps],
          ?assertEqual(lists:reverse(lists:sort(Ratings)), Ratings),
          ?assert(lists:all(fun(R) -> R >= 85 end, Ratings))
      end},
     {"Given a player name, When searching, Then Neymar is found",
      fun() ->
          {ok, #{players := Ps}} = brazil_soccer_query:search_players(#{name => <<"neymar">>}),
          ?assert(lists:any(fun(P) -> binary:match(P#player.name, <<"Neymar">>) =/= nomatch end, Ps))
      end}].

stats_tests() ->
    [{"Given a season, When summarising, Then home+draw+away percentages total about 100",
      fun() ->
          {ok, R} = brazil_soccer_query:stats_summary(#{season => 2019, competition => <<"Brasileirao">>}),
          Total = maps:get(home_win_pct, R) + maps:get(draw_pct, R) + maps:get(away_win_pct, R),
          ?assert(abs(Total - 100.0) < 0.5),
          ?assert(maps:get(avg_goals_per_match, R) > 0)
      end}].

protocol_tests() ->
    [{"Given an initialize request, When handled, Then protocol version and tools capability return",
      fun() ->
          Resp = json:decode(brazil_soccer_mcp:handle_line(
              <<"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}">>)),
          ?assertMatch(#{<<"id">> := 1, <<"result">> := #{<<"capabilities">> := #{<<"tools">> := _}}},
                       Resp)
      end},
     {"Given a notification, When received, Then no reply is sent",
      fun() ->
          ?assertEqual(no_reply, brazil_soccer_mcp:handle_line(
              <<"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}">>))
      end},
     {"Given tools/list, When handled, Then all seven tools are advertised",
      fun() ->
          #{<<"result">> := #{<<"tools">> := Tools}} = json:decode(brazil_soccer_mcp:handle_line(
              <<"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}">>)),
          Names = lists:sort([maps:get(<<"name">>, T) || T <- Tools]),
          ?assertEqual(7, length(Names)),
          ?assert(lists:member(<<"find_matches">>, Names))
      end},
     {"Given a tools/call with UTF-8 team name, When handled, Then matching text is returned",
      fun() ->
          Req = unicode:characters_to_binary(
                  "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":"
                  "{\"name\":\"team_record\",\"arguments\":{\"team\":\"Grêmio\",\"season\":2019}}}"),
          #{<<"result">> := #{<<"content">> := [#{<<"text">> := Text}], <<"isError">> := false}}
              = json:decode(brazil_soccer_mcp:handle_line(Req)),
          ?assertNotEqual(nomatch, binary:match(Text, <<"Matches:">>))
      end},
     {"Given invalid arguments, When called, Then the tool reports an error result",
      fun() ->
          #{<<"result">> := #{<<"isError">> := true}} = json:decode(brazil_soccer_mcp:handle_line(
              <<"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":"
                "{\"name\":\"standings\",\"arguments\":{\"season\":\"abc\"}}}">>))
      end},
     {"Given an unknown method, When handled, Then method-not-found is returned",
      fun() ->
          #{<<"error">> := #{<<"code">> := -32601}} = json:decode(brazil_soccer_mcp:handle_line(
              <<"{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"nope\"}">>))
      end},
     {"Given malformed JSON, When handled, Then a parse error is returned",
      fun() ->
          #{<<"error">> := #{<<"code">> := -32700}} = json:decode(brazil_soccer_mcp:handle_line(
              <<"{not json">>))
      end}].

involves(M, A, B) ->
    Keys = [M#match.home_key, M#match.away_key],
    lists:any(fun(K) -> binary:match(K, A) =/= nomatch end, Keys) andalso
        lists:any(fun(K) -> binary:match(K, B) =/= nomatch end, Keys).
