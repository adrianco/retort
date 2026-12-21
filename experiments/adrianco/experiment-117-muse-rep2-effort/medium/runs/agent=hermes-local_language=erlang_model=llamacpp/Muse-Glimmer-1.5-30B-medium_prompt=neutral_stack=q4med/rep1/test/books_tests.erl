-module(books_tests).
-include_lib("eunit/include/eunit.hrl").

%% Integration tests: start the real app on port 0 with a fresh Mnesia
%% dir, exercise the HTTP API via httpc.

books_test_() ->
    {setup,
     fun setup/0,
     fun teardown/1,
     {with, [
         fun health_test/1,
         fun create_and_get_test/1,
         fun validation_test/1,
         fun list_and_author_filter_test/1,
         fun update_test/1,
         fun delete_test/1,
         fun not_found_and_invalid_json_test/1
     ]}}.

%% ------------------------------------------------------------------
%% Fixture
%% ------------------------------------------------------------------

setup() ->
    Dir = filename:join(tmp_dir(), "books_test_" ++ integer_to_list(erlang:unique_integer([positive]))),
    ok = filelib:ensure_dir(filename:join(Dir, "placeholder")),
    application:load(books),
    application:set_env(books, dir, Dir),
    application:set_env(books, port, 0),
    _ = application:ensure_all_started(inets),
    {ok, _} = application:ensure_all_started(books),
    Port = wait_port(50),
    #{port => Port, dir => Dir}.

teardown(#{dir := Dir}) ->
    _ = application:stop(books),
    _ = inets:stop(),
    _ = file:del_dir_r(Dir),
    ok.

wait_port(0) -> error(listener_never_bound);
wait_port(N) ->
    try ranch:get_port(books_listener) of
        P when is_integer(P), P > 0 -> P
    catch _:_ -> timer:sleep(50), wait_port(N - 1)
    end.

tmp_dir() ->
    case os:getenv("TMPDIR") of false -> "/tmp"; "" -> "/tmp"; D -> D end.

base(#{port := Port}) -> "http://127.0.0.1:" ++ integer_to_list(Port).

%% ------------------------------------------------------------------
%% httpc helpers (OTP 29: bodyless methods need 2-tuple, others 4-tuple)
%% ------------------------------------------------------------------

request(Method, Url, Body) ->
    case Method of
        get -> httpc:request(Method, {Url, []}, [{timeout, 5000}], [{body_format, binary}]);
        _ -> httpc:request(Method, {Url, [], "application/json", Body}, [{timeout, 5000}], [{body_format, binary}])
    end.

call(Method, Ctx, Path, Body) ->
    case request(Method, base(Ctx) ++ Path, Body) of
        {ok, {{_HTTP, Status, _}, _Headers, RespBody}} -> {Status, RespBody};
        Other -> error({httpc_failed, Method, Path, Other})
    end.

get_json(Ctx, Path) ->
    {Status, Body} = call(get, Ctx, Path, <<>>),
    {Status, json:decode(Body)}.

post_json(Ctx, Path, Map) -> call(post, Ctx, Path, json:encode(Map)).
put_json(Ctx, Path, Map) -> call(put, Ctx, Path, json:encode(Map)).

dune() -> #{<<"title">> => <<"Dune">>, <<"author">> => <<"Frank Herbert">>,
            <<"year">> => 1965, <<"isbn">> => <<"9780441172719">>}.
hobbit() -> #{<<"title">> => <<"The Hobbit">>, <<"author">> => <<"J.R.R. Tolkien">>,
              <<"year">> => 1937, <<"isbn">> => <<"9780547928227">>}.

%% ------------------------------------------------------------------
%% Tests
%% ------------------------------------------------------------------

health_test(Ctx) ->
    {200, #{<<"status">> := <<"ok">>}} = get_json(Ctx, "/health"),
    ok.

create_and_get_test(Ctx) ->
    {201, CreatedBody} = post_json(Ctx, "/books", dune()),
    Created = json:decode(CreatedBody),
    ?assert(is_integer(maps:get(<<"id">>, Created))),
    <<"Dune">> = maps:get(<<"title">>, Created),
    1965 = maps:get(<<"year">>, Created),
    {200, Got} = get_json(Ctx, "/books/" ++ integer_to_list(maps:get(<<"id">>, Created))),
    ?assertEqual(Created, Got).

validation_test(Ctx) ->
    {400, _} = post_json(Ctx, "/books", #{<<"author">> => <<"Someone">>}),
    {400, _} = post_json(Ctx, "/books", #{<<"title">> => <<"No Author">>}),
    {400, _} = post_json(Ctx, "/books", #{<<"title">> => <<"">>, <<"author">> => <<"A">>}),
    {400, _} = post_json(Ctx, "/books", #{<<"title">> => <<"Bad Year">>, <<"author">> => <<"A">>, <<"year">> => <<"nineteen">>}),
    ok.

list_and_author_filter_test(Ctx) ->
    {200, Before} = get_json(Ctx, "/books"),
    Author = <<"ListFilter Author">>,
    {201, _} = post_json(Ctx, "/books", #{<<"title">> => <<"Book One">>, <<"author">> => Author, <<"year">> => 2001}),
    {201, _} = post_json(Ctx, "/books", #{<<"title">> => <<"Book Two">>, <<"author">> => <<"Other Author">>, <<"year">> => 2002}),
    {201, _} = post_json(Ctx, "/books", #{<<"title">> => <<"Book Three">>, <<"author">> => Author, <<"year">> => 2003}),
    {200, All} = get_json(Ctx, "/books"),
    ?assertEqual(length(Before) + 3, length(All)),
    {200, Filtered} = get_json(Ctx, "/books?author=ListFilter%20Author"),
    ?assertEqual(2, length(Filtered)),
    ?assertMatch([#{<<"title">> := <<"Book One">>}, #{<<"title">> := <<"Book Three">>}], Filtered),
    {200, Lower} = get_json(Ctx, "/books?author=listfilter"),
    ?assertEqual(2, length(Lower)),
    {200, []} = get_json(Ctx, "/books?author=NobodyUnique"),
    ok.

update_test(Ctx) ->
    {201, Created} = post_json(Ctx, "/books", dune()),
    Id = maps:get(<<"id">>, json:decode(Created)),
    {200, UpdatedBody} = put_json(Ctx, "/books/" ++ integer_to_list(Id),
                                  #{<<"title">> => <<"Dune (revised)">>, <<"author">> => <<"Frank Herbert">>,
                                    <<"year">> => 1965, <<"isbn">> => <<"9780441172719">>}),
    ?assertEqual(<<"Dune (revised)">>, maps:get(<<"title">>, json:decode(UpdatedBody))),
    {200, Got} = get_json(Ctx, "/books/" ++ integer_to_list(Id)),
    ?assertEqual(<<"Dune (revised)">>, maps:get(<<"title">>, Got)),
    {404, _} = put_json(Ctx, "/books/9999", dune()),
    ok.

delete_test(Ctx) ->
    {201, Created} = post_json(Ctx, "/books", hobbit()),
    Id = maps:get(<<"id">>, json:decode(Created)),
    {204, <<>>} = call(delete, Ctx, "/books/" ++ integer_to_list(Id), <<>>),
    {404, _} = get_json(Ctx, "/books/" ++ integer_to_list(Id)),
    {404, _} = call(delete, Ctx, "/books/" ++ integer_to_list(Id), <<>>),
    ok.

not_found_and_invalid_json_test(Ctx) ->
    {404, _} = get_json(Ctx, "/books/4242"),
    {404, _} = get_json(Ctx, "/nope"),
    {400, _} = call(post, Ctx, "/books", <<"not json">>),
    {400, _} = call(post, Ctx, "/books", <<"[1,2]">>),
    ok.
