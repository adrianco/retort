%% End-to-end HTTP tests against a real Cowboy listener and SQLite file.
-module(book_api_tests).
-include_lib("eunit/include/eunit.hrl").

api_test_() ->
    {setup,
     fun setup/0,
     fun teardown/1,
     fun(Base) ->
         {inorder,
          [?_test(health_check(Base)),
           ?_test(create_get_update_delete_flow(Base)),
           ?_test(create_validates_input(Base)),
           ?_test(malformed_json_is_400(Base)),
           ?_test(list_filters_by_author(Base)),
           ?_test(unknown_and_invalid_ids_are_404(Base)),
           ?_test(unsupported_method_is_405(Base))]}
     end}.

setup() ->
    {ok, _} = application:ensure_all_started(inets),
    {ok, _} = application:ensure_all_started(cowboy),
    {ok, _} = application:ensure_all_started(esqlite),
    Path = book_test_util:start_store(),
    ok = book_test_util:start_http(),
    {Path, "http://127.0.0.1:" ++ integer_to_list(book_test_util:port())}.

teardown({Path, _Base}) ->
    ok = book_test_util:stop_http(),
    ok = book_test_util:stop_store(Path).

request(Method, Url, Body) ->
    Headers = [{"accept", "application/json"}],
    Req = case Body of
        none -> {Url, Headers};
        _ -> {Url, Headers, "application/json", Body}
    end,
    {ok, {{_, Status, _}, RespHeaders, RespBody}} =
        httpc:request(Method, Req, [], [{body_format, binary}]),
    {Status, RespHeaders, decode(RespBody)}.

decode(<<>>) -> undefined;
decode(Body) -> json:decode(Body).

health_check({_, Base}) ->
    ?assertMatch({200, _, #{<<"status">> := <<"ok">>}},
                 request(get, Base ++ "/health", none)).

create_get_update_delete_flow({_, Base}) ->
    Payload = <<"{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"978-0441172719\"}">>,
    {201, Headers, Book} = request(post, Base ++ "/books", Payload),
    Id = maps:get(<<"id">>, Book),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, Book)),
    ?assertEqual(1965, maps:get(<<"year">>, Book)),
    ?assertEqual(binary_to_list(iolist_to_binary(["/books/", integer_to_list(Id)])),
                 proplists:get_value("location", Headers)),

    Url = Base ++ "/books/" ++ integer_to_list(Id),
    ?assertMatch({200, _, #{<<"title">> := <<"Dune">>}}, request(get, Url, none)),

    Update = <<"{\"title\":\"Dune Messiah\",\"author\":\"Frank Herbert\"}">>,
    ?assertMatch({200, _, #{<<"title">> := <<"Dune Messiah">>, <<"year">> := null}},
                 request(put, Url, Update)),

    ?assertMatch({204, _, undefined}, request(delete, Url, none)),
    ?assertMatch({404, _, _}, request(get, Url, none)).

create_validates_input({_, Base}) ->
    {400, _, #{<<"errors">> := Errors1}} =
        request(post, Base ++ "/books", <<"{\"author\":\"Only Author\"}">>),
    ?assertEqual([<<"title is required">>], Errors1),

    {400, _, #{<<"errors">> := Errors2}} =
        request(post, Base ++ "/books", <<"{\"title\":\"\",\"author\":\"\"}">>),
    ?assertEqual(2, length(Errors2)),

    {400, _, _} = request(put, Base ++ "/books/1",
                          <<"{\"title\":\"T\"}">>).

malformed_json_is_400({_, Base}) ->
    {400, _, #{<<"errors">> := [<<"malformed JSON body">>]}} =
        request(post, Base ++ "/books", <<"{not json">>).

list_filters_by_author({_, Base}) ->
    [{201, _, _} = request(post, Base ++ "/books", Body) || Body <- [
        <<"{\"title\":\"Q1\",\"author\":\"Quinn\"}">>,
        <<"{\"title\":\"Q2\",\"author\":\"Quinn\"}">>,
        <<"{\"title\":\"R1\",\"author\":\"Rivera\"}">>]],
    {200, _, Quinn} = request(get, Base ++ "/books?author=Quinn", none),
    ?assertEqual([<<"Q1">>, <<"Q2">>], [maps:get(<<"title">>, B) || B <- Quinn]),
    {200, _, All} = request(get, Base ++ "/books", none),
    ?assert(length(All) >= 3).

unknown_and_invalid_ids_are_404({_, Base}) ->
    ?assertMatch({404, _, _}, request(get, Base ++ "/books/987654", none)),
    ?assertMatch({404, _, _}, request(get, Base ++ "/books/abc", none)),
    ?assertMatch({404, _, _}, request(delete, Base ++ "/books/987654", none)).

unsupported_method_is_405({_, Base}) ->
    ?assertMatch({405, _, _}, request(put, Base ++ "/books", <<"{}">>)),
    ?assertMatch({405, _, _}, request(post, Base ++ "/health", <<"{}">>)).
