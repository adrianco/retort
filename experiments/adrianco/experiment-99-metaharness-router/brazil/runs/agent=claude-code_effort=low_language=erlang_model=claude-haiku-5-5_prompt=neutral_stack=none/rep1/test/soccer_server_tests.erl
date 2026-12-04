%%% @doc JSON-RPC / MCP protocol tests for soccer_mcp_server and the tool layer.
%%% Scenarios drive the server with raw request lines, as a client would send them.
-module(soccer_server_tests).

-include_lib("eunit/include/eunit.hrl").

protocol_test_() ->
    {setup,
     fun soccer_test_support:fixture_db/0,
     fun(_) -> ok end,
     fun(Db) ->
             [
              {"Given an initialize request, When handled, Then protocol version and tool capability are returned",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}">>),
                       Result = maps:get(<<"result">>, Resp),
                       ?assertEqual(1, maps:get(<<"id">>, Resp)),
                       ?assertEqual(<<"2024-11-05">>, maps:get(<<"protocolVersion">>, Result)),
                       ?assert(maps:is_key(<<"tools">>, maps:get(<<"capabilities">>, Result)))
               end},
              {"Given a notification, When handled, Then no reply is produced",
               fun() ->
                       ?assertEqual(noreply,
                                    soccer_mcp_server:handle_line(
                                      <<"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}">>, Db))
               end},
              {"Given a blank line, When handled, Then nothing is written",
               fun() ->
                       ?assertEqual(noreply, soccer_mcp_server:handle_line(<<"   \n">>, Db))
               end},
              {"Given tools/list, When handled, Then all six query tools are advertised with schemas",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}">>),
                       Tools = maps:get(<<"tools">>, maps:get(<<"result">>, Resp)),
                       Names = lists:sort([maps:get(<<"name">>, T) || T <- Tools]),
                       ?assertEqual([<<"competition_standings">>, <<"head_to_head">>, <<"league_stats">>,
                                     <<"search_matches">>, <<"search_players">>, <<"team_record">>], Names),
                       [T | _] = Tools,
                       ?assertMatch(#{<<"type">> := <<"object">>}, maps:get(<<"inputSchema">>, T))
               end},
              {"Given a tools/call for team_record, When handled, Then the result is JSON text with the record",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\","
                                         "\"params\":{\"name\":\"team_record\","
                                         "\"arguments\":{\"team\":\"Corinthians\",\"season\":2023}}}">>),
                       Result = maps:get(<<"result">>, Resp),
                       ?assertEqual(false, maps:get(<<"isError">>, Result)),
                       [Content] = maps:get(<<"content">>, Result),
                       Record = json:decode(maps:get(<<"text">>, Content)),
                       ?assertEqual(2, maps:get(<<"played">>, Record))
               end},
              {"Given team_record without a team, When called, Then a tool error is returned (not a protocol error)",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\","
                                         "\"params\":{\"name\":\"team_record\",\"arguments\":{}}}">>),
                       Result = maps:get(<<"result">>, Resp),
                       ?assertEqual(true, maps:get(<<"isError">>, Result)),
                       ?assertNot(maps:is_key(<<"error">>, Resp))
               end},
              {"Given an invalid date, When searching, Then a tool error explains the format",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\","
                                         "\"params\":{\"name\":\"search_matches\","
                                         "\"arguments\":{\"date_from\":\"sometime\"}}}">>),
                       Result = maps:get(<<"result">>, Resp),
                       ?assertEqual(true, maps:get(<<"isError">>, Result))
               end},
              {"Given an unknown tool, When called, Then a JSON-RPC invalid-params error is returned",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\","
                                         "\"params\":{\"name\":\"nope\",\"arguments\":{}}}">>),
                       ?assertEqual(-32602, maps:get(<<"code">>, maps:get(<<"error">>, Resp)))
               end},
              {"Given an unknown method with an id, When handled, Then method-not-found is returned",
               fun() ->
                       Resp = call(Db, <<"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"resources/list\"}">>),
                       ?assertEqual(-32601, maps:get(<<"code">>, maps:get(<<"error">>, Resp)))
               end},
              {"Given malformed JSON, When handled, Then a parse error with null id is returned",
               fun() ->
                       Resp = call(Db, <<"garbage">>),
                       ?assertEqual(null, maps:get(<<"id">>, Resp)),
                       ?assertEqual(-32700, maps:get(<<"code">>, maps:get(<<"error">>, Resp)))
               end}
             ]
     end}.

call(Db, Line) ->
    {reply, Reply} = soccer_mcp_server:handle_line(Line, Db),
    json:decode(Reply).
