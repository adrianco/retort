-module(books_tests).
-compile([nowarn_unused_function, nowarn_unused_variable]).
-include_lib("eunit/include/eunit.hrl").

is_error({error, _}) -> true;
is_error(_) -> false.

%% Unit tests for validation (no server needed).
validate_ok_test() ->
    ?assertEqual(ok, books_store:validate(#{title => <<"Dune">>, author => <<"Herbert">>, year => 1965, isbn => <<"978-0">>})),
    ?assertEqual(ok, books_store:validate(#{title => <<"Dune">>, author => <<"Herbert">>})).

validate_missing_title_test() ->
    Result = books_store:validate(#{author => <<"Herbert">>}),
    ?assert(is_error(Result)).

validate_missing_author_test() ->
    Result = books_store:validate(#{title => <<"Dune">>}),
    ?assert(is_error(Result)).

validate_empty_and_bad_types_test() ->
    R1 = books_store:validate(#{title => <<"  ">>, author => <<"A">>}),
    ?assert(is_error(R1)),
    R2 = books_store:validate(#{title => <<"T">>, author => <<"A">>, year => <<"1965">>}),
    ?assert(is_error(R2)),
    R3 = books_store:validate(#{title => 42, author => <<"A">>}),
    ?assert(is_error(R3)).

%% Integration tests over real HTTP.
http_integration_test() ->
    Fixture = setup_server(),
    try
        health_test(Fixture),
        create_and_get_test(Fixture),
        validation_400_test(Fixture),
        list_and_filter_test(Fixture),
        update_and_delete_test(Fixture),
        not_found_test(Fixture)
    after
        teardown_server(Fixture)
    end.

setup_server() ->
    Dir = filename:join([os:getenv("TMPDIR", "/tmp"), "books_test_" ++ integer_to_list(erlang:unique_integer([positive]))]),
    file:make_dir(Dir),
    ok = application:load(books),
    ok = application:set_env(books, port, 0),
    ok = application:set_env(books, db_dir, Dir),
    {ok, _} = application:ensure_all_started(inets),
    {ok, _} = application:ensure_all_started(books),
    Port = poll_port(50),
    {Port, Dir}.

teardown_server({Port, Dir}) ->
    _ = application:stop(books),
    try mnesia:stop() catch _:_ -> ok end,
    file:del_dir_r(Dir),
    Port.

poll_port(0) -> error(no_listener);
poll_port(N) ->
    try ranch:get_port(books_listener) of
        P when is_integer(P), P > 0 -> P
    catch _:_ -> timer:sleep(50), poll_port(N - 1)
    end.

base(Port) -> "http://127.0.0.1:" ++ integer_to_list(Port).

req(Method, Url, Body) ->
    httpc:set_options([{timeout, 5000}]),
    case Method of
        get ->
            {ok, {{_, Status, _}, _, Resp}} = httpc:request(get, {Url, []}, [], [{body_format, binary}]),
            {Status, Resp};
        _ ->
            {ok, {{_, Status, _}, _, Resp}} = httpc:request(Method, {Url, [], "application/json", Body}, [], [{body_format, binary}]),
            {Status, Resp}
    end.

health_test({Port, _}) ->
    {200, Body} = req(get, base(Port) ++ "/health", <<>>),
    ?assertEqual(#{<<"status">> => <<"ok">>}, jsx:decode(Body, [{return_maps, true}])).

create_and_get_test({Port, _}) ->
    books_store:clear(),
    {201, Body} = req(post, base(Port) ++ "/books",
                      <<"{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"9780441172719\"}">>),
    Book = jsx:decode(Body, [{return_maps, true}]),
    ?assertEqual(1, maps:get(<<"id">>, Book)),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, Book)),
    {200, Body2} = req(get, base(Port) ++ "/books/1", <<>>),
    ?assertEqual(Book, jsx:decode(Body2, [{return_maps, true}])).

validation_400_test({Port, _}) ->
    {400, _} = req(post, base(Port) ++ "/books", <<"{\"author\":\"Nobody\"}">>),
    {400, _} = req(post, base(Port) ++ "/books", <<"{\"title\":\"T\"}">>),
    {400, _} = req(post, base(Port) ++ "/books", <<"not json">>).

list_and_filter_test({Port, _}) ->
    books_store:clear(),
    {201, _} = req(post, base(Port) ++ "/books", <<"{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}">>),
    {201, _} = req(post, base(Port) ++ "/books", <<"{\"title\":\"Neuromancer\",\"author\":\"William Gibson\"}">>),
    {200, All} = req(get, base(Port) ++ "/books", <<>>),
    ?assertEqual(2, length(jsx:decode(All, [{return_maps, true}]))),
    {200, Filtered} = req(get, base(Port) ++ "/books" ++ [$? | "author=herbert"], <<>>),
    FilteredBooks = jsx:decode(Filtered, [{return_maps, true}]),
    ?assertEqual(1, length(FilteredBooks)),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, hd(FilteredBooks))),
    {200, Empty} = req(get, base(Port) ++ "/books" ++ [$? | "author=Nope"], <<>>),
    ?assertEqual([], jsx:decode(Empty, [{return_maps, true}])).

update_and_delete_test({Port, _}) ->
    books_store:clear(),
    {201, Created} = req(post, base(Port) ++ "/books", <<"{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}">>),
    Id = maps:get(<<"id">>, jsx:decode(Created, [{return_maps, true}])),
    Url = base(Port) ++ "/books/" ++ integer_to_list(Id),
    {200, Updated} = req(put, Url, <<"{\"title\":\"Dune Messiah\",\"author\":\"Frank Herbert\",\"year\":1969}">>),
    ?assertEqual(<<"Dune Messiah">>, maps:get(<<"title">>, jsx:decode(Updated, [{return_maps, true}]))),
    {204, <<>>} = req(delete, Url, <<>>),
    {404, _} = req(get, Url, <<>>).

not_found_test({Port, _}) ->
    {404, _} = req(get, base(Port) ++ "/books/999999", <<>>),
    {404, _} = req(delete, base(Port) ++ "/books/999999", <<>>),
    {404, _} = req(put, base(Port) ++ "/books/999999", <<"{\"title\":\"X\",\"author\":\"Y\"}">>).
