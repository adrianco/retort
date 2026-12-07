%% @doc End-to-end HTTP integration tests.
%%
%% Starts the real application on an ephemeral port with a throwaway Mnesia
%% directory, then drives every endpoint over HTTP with httpc and asserts the
%% status codes and JSON bodies.
-module(books_api_tests).

-include_lib("eunit/include/eunit.hrl").

%% @doc A single integration test that boots the real server once and drives
%% every endpoint over HTTP sequentially, all within one process.
%%
%% Why one test rather than nine {with} subtests: eunit schedules sibling
%% subtests in parallel by default. Parallel httpc requests against the shared
%% server were observed to interleave (a filtered list request picking up an
%% unfiltered response, ids allocated out of order), which made count-based
%% assertions flaky. Running the requests inline here keeps them strictly
%% sequential and the assertions deterministic. Each endpoint still has its
%% own dedicated helper function below, and any failure reports the exact
%% assertion line.
api_integration_test() ->
    State = setup_all(),
    try
        health_test(State),
        create_and_get_test(State),
        create_validation_test(State),
        list_test(State),
        filter_test(State),
        update_test(State),
        delete_test(State),
        not_found_test(State),
        method_not_allowed_test(State),
        ok
    after
        teardown_all(State)
    end.

%% ------------------------------------------------------------------
%% Fixture
%% ------------------------------------------------------------------

setup_all() ->
    {ok, _} = application:ensure_all_started(inets),
    Dir = temp_mnesia_dir(),
    ok = application:load(books),
    ok = application:set_env(books, port, 0),
    ok = application:set_env(books, mnesia_dir, Dir),
    {ok, _} = application:ensure_all_started(books),
    Port = books_app:listener_port(),
    #{port => Port}.

teardown_all(_State) ->
    _ = application:stop(books),
    ok.

temp_mnesia_dir() ->
    Base = case os:getenv("TMPDIR") of
        false -> "/tmp";
        "" -> "/tmp";
        D -> D
    end,
    %% erlang:unique_integer/1 restarts from 1 on every fresh node, so it is
    %% NOT unique across test runs: it would reuse one stale mnesia directory
    %% and accumulate books between runs (breaking count-based assertions).
    %% system_time(nanosecond) is wall-clock time and therefore unique per run.
    Unique = integer_to_list(erlang:system_time(nanosecond)),
    filename:join([Base, "books_api_tests_" ++ Unique]).

%% ------------------------------------------------------------------
%% HTTP helpers
%% ------------------------------------------------------------------

request(Method, Port, Path, Body) ->
    Url = "http://127.0.0.1:" ++ integer_to_list(Port) ++ Path,
    HttpReq = case Method of
        get -> {Url, []};
        _ -> {Url, [], "application/json", Body}
    end,
    {ok, {{_, Status, _}, Headers, RespBody}} =
        httpc:request(Method, HttpReq, [], [{body_format, binary}]),
    {Status, Headers, RespBody}.

get(Port, Path) -> request(get, Port, Path, <<>>).
post(Port, Path, Body) -> request(post, Port, Path, Body).
put(Port, Path, Body) -> request(put, Port, Path, Body).
delete(Port, Path) -> request(delete, Port, Path, <<>>).

json_body(Term) -> iolist_to_binary(json:encode(Term)).

%% json:decode/1 returns the decoded term directly and THROWS on invalid input.
decode_json(Body) ->
    try json:decode(Body)
    catch
        EC:ER -> erlang:error({expected_json, {EC, ER}, Body})
    end.

header_value(Name, Headers) ->
    Target = string:lowercase(Name),
    Pairs = [{string:lowercase(norm_key(K)), V} || {K, V} <- Headers],
    case [V || {K, V} <- Pairs, K =:= Target] of
        %% httpc may return header values as strings or binaries; normalize.
        [V | _] -> iolist_to_binary(V);
        [] -> undefined
    end.

norm_key(K) when is_list(K) -> K;
norm_key(K) when is_binary(K) -> binary_to_list(K);
norm_key(K) when is_atom(K) -> atom_to_list(K).

%% ------------------------------------------------------------------
%% Tests
%% ------------------------------------------------------------------

health_test(#{port := Port}) ->
    {200, _H, Body} = get(Port, "/health"),
    ?assertEqual(#{<<"status">> => <<"ok">>}, decode_json(Body)).

create_and_get_test(#{port := Port}) ->
    Body = json_body(#{
        <<"title">> => <<"The Hobbit">>,
        <<"author">> => <<"J.R.R. Tolkien">>,
        <<"year">> => 1937,
        <<"isbn">> => <<"978-0261103283">>
    }),
    {201, Headers, RespBody} = post(Port, "/books", Body),
    Created = decode_json(RespBody),
    ?assertEqual(<<"The Hobbit">>, maps:get(<<"title">>, Created)),
    ?assertEqual(<<"J.R.R. Tolkien">>, maps:get(<<"author">>, Created)),
    ?assertEqual(1937, maps:get(<<"year">>, Created)),
    Id = maps:get(<<"id">>, Created),
    ?assert(is_integer(Id)),
    %% Location header points at the new resource
    case header_value("location", Headers) of
        undefined -> erlang:error(missing_location_header);
        Loc -> ?assertEqual(<<"/books/", (integer_to_binary(Id))/binary>>, Loc)
    end,
    %% Round-trip: GET returns the same representation
    {200, _H2, GetBody} = get(Port, "/books/" ++ integer_to_list(Id)),
    ?assertEqual(Created, decode_json(GetBody)).

create_validation_test(#{port := Port}) ->
    {400, _H1, B1} = post(Port, "/books", json_body(#{<<"author">> => <<"NoTitle">>})),
    ?assertMatch(#{<<"error">> := _}, decode_json(B1)),
    {400, _H2, B2} = post(Port, "/books", json_body(#{<<"title">> => <<"NoAuthor">>})),
    ?assertMatch(#{<<"error">> := _}, decode_json(B2)),
    {400, _H3, _B3} = post(Port, "/books", json_body(#{<<"title">> => <<"   ">>, <<"author">> => <<"X">>})),
    {400, _H4, _B4} = post(Port, "/books", <<"{not valid json">>),
    ok.

list_test(#{port := Port}) ->
    {201, _H1, _B1} = post(Port, "/books", json_body(#{<<"title">> => <<"Book1">>, <<"author">> => <<"AuthorOne">>})),
    {201, _H2, _B2} = post(Port, "/books", json_body(#{<<"title">> => <<"Book2">>, <<"author">> => <<"AuthorTwo">>})),
    {200, _H3, ListBody} = get(Port, "/books"),
    List = decode_json(ListBody),
    ?assert(is_list(List)),
    Titles = [maps:get(<<"title">>, B) || B <- List],
    ?assert(lists:member(<<"Book1">>, Titles)),
    ?assert(lists:member(<<"Book2">>, Titles)).

filter_test(#{port := Port}) ->
    {201, _H1, _B1} = post(Port, "/books", json_body(#{<<"title">> => <<"Alpha">>, <<"author">> => <<"Zedberry">>})),
    {201, _H2, _B2} = post(Port, "/books", json_body(#{<<"title">> => <<"Beta">>, <<"author">> => <<"Otherperson">>})),
    %% case-insensitive substring filter on author
    {200, _H3, F1} = get(Port, "/books?author=zedberry"),
    List1 = decode_json(F1),
    ?assertEqual(1, length(List1)),
    ?assertEqual(<<"Alpha">>, maps_get_title(hd(List1))),
    {200, _H4, F2} = get(Port, "/books?author=nobodyhere"),
    ?assertEqual([], decode_json(F2)).

maps_get_title(B) -> maps:get(<<"title">>, B).

update_test(#{port := Port}) ->
    {201, _H1, B1} = post(Port, "/books", json_body(#{<<"title">> => <<"Old">>, <<"author">> => <<"Author">>})),
    Id = maps:get(<<"id">>, decode_json(B1)),
    Path = "/books/" ++ integer_to_list(Id),
    {200, _H2, UBody} = put(Port, Path, json_body(#{<<"title">> => <<"New">>, <<"author">> => <<"Author">>, <<"year">> => 2020})),
    Updated = decode_json(UBody),
    ?assertEqual(<<"New">>, maps:get(<<"title">>, Updated)),
    ?assertEqual(2020, maps:get(<<"year">>, Updated)),
    {200, _H3, GBody} = get(Port, Path),
    ?assertEqual(<<"New">>, maps:get(<<"title">>, decode_json(GBody))),
    %% PUT to a missing id -> 404
    {404, _H4, _} = put(Port, "/books/999999", json_body(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>})).

delete_test(#{port := Port}) ->
    {201, _H1, B1} = post(Port, "/books", json_body(#{<<"title">> => <<"ToDelete">>, <<"author">> => <<"Author">>})),
    Id = maps:get(<<"id">>, decode_json(B1)),
    Path = "/books/" ++ integer_to_list(Id),
    {200, _H2, DBody} = delete(Port, Path),
    ?assertEqual(true, maps:get(<<"deleted">>, decode_json(DBody))),
    {404, _H3, _} = get(Port, Path),
    {404, _H4, _} = delete(Port, Path).

not_found_test(#{port := Port}) ->
    {404, _H, B} = get(Port, "/books/999999"),
    ?assertMatch(#{<<"error">> := _}, decode_json(B)),
    {404, _H2, _} = get(Port, "/nonexistent"),
    {404, _H3, _} = get(Port, "/books/abc").

method_not_allowed_test(#{port := Port}) ->
    {405, _H, _} = delete(Port, "/books"),
    {405, _H2, _} = post(Port, "/health", <<>>),
    ok.