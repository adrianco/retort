-module(books_http_tests).

-include_lib("eunit/include/eunit.hrl").

%% End-to-end integration tests: the real application (Cowboy listener +
%% Mnesia storage) is started on an ephemeral port against a throwaway
%% storage directory, and every endpoint is exercised over real HTTP using
%% httpc.

-define(HTTP_TIMEOUT, 15000).

books_api_test_() ->
    {setup,
        fun setup/0,
        fun teardown/1,
        {with,
            [
                fun health_check_test/1,
                fun create_book_test/1,
                fun create_book_optional_fields_test/1,
                fun create_book_coerces_year_test/1,
                fun create_book_requires_title_test/1,
                fun create_book_requires_author_test/1,
                fun create_book_rejects_blank_title_test/1,
                fun create_book_rejects_invalid_json_test/1,
                fun create_book_rejects_non_object_test/1,
                fun list_books_test/1,
                fun filter_books_by_author_test/1,
                fun get_missing_book_test/1,
                fun get_book_with_non_numeric_id_test/1,
                fun update_book_test/1,
                fun update_book_partial_test/1,
                fun update_missing_book_test/1,
                fun update_book_rejects_bad_payload_test/1,
                fun delete_book_test/1,
                fun unknown_route_test/1,
                fun method_not_allowed_test/1
            ]}}.

%% -- fixtures ---------------------------------------------------------------

setup() ->
    %% httpc lives in the inets application.
    {ok, _} = application:ensure_all_started(inets),
    %% Load the app FIRST: set_env values for a not-yet-loaded application
    %% are overwritten by the .app file's env when it gets loaded.
    ok = application:load(books),
    Dir = unique_temp_dir(),
    ok = application:set_env(books, port, 0),
    ok = application:set_env(books, storage_dir, Dir),
    {ok, _} = application:ensure_all_started(books),
    Port = books_listener:port(),
    ?assert(is_integer(Port)),
    #{port => Port, dir => Dir}.

teardown(Ctx) ->
    %% books_app:stop/1 stops the listener tree and Mnesia; the schema and
    %% the throwaway directory are then removed.
    ignore_errors(fun() -> application:stop(books) end),
    ignore_errors(fun() -> mnesia:delete_schema([node()]) end),
    Dir = maps:get(dir, Ctx),
    ignore_errors(fun() -> os:cmd("rm -rf '" ++ Dir ++ "'") end),
    ok.

ignore_errors(Fun) ->
    try Fun() catch _:_ -> ok end.

%% There is no System module in Erlang; TMPDIR with a /tmp fallback.
unique_temp_dir() ->
    Tmp = case os:getenv("TMPDIR") of
        false -> "/tmp";
        "" -> "/tmp";
        T -> T
    end,
    Suffix = integer_to_list(erlang:unique_integer([monotonic, positive])),
    filename:join([Tmp, "books_mnesia_test_" ++ Suffix]).

%% -- HTTP helper ------------------------------------------------------------

http(Method, Ctx, Path) ->
    http(Method, Ctx, Path, <<>>).

http(Method, Ctx, Path, Body) ->
    Port = maps:get(port, Ctx),
    Url = lists:flatten(io_lib:format("http://127.0.0.1:~p~s", [Port, Path])),
    %% inets request-form rules: bodyless methods (get/head/options) only
    %% accept the 2-tuple {Url, Headers}; post/put/patch/delete need the
    %% 4-tuple {Url, Headers, ContentType, Body} (2-tuples are rejected
    %% with invalid_request for those).
    Request = case Method of
        get -> {Url, []};
        head -> {Url, []};
        options -> {Url, []};
        _ -> {Url, [], "application/json", Body}
    end,
    HttpOpts = [{timeout, ?HTTP_TIMEOUT}],
    Opts = [{body_format, binary}],
    case httpc:request(Method, Request, HttpOpts, Opts) of
        {ok, {{_Proto, Status, _Reason}, Headers, RespBody}} ->
            {Status, Headers, RespBody};
        {error, Reason} ->
            erlang:error({http_request_failed, Method, Path, Reason})
    end.

create_book(Ctx, Title, Author) ->
    Body = books_json:encode(#{<<"title">> => Title, <<"author">> => Author}),
    {201, Headers, RespBody} = http(post, Ctx, "/books", Body),
    Location = header(<<"location">>, Headers),
    ?assertMatch(<<"/books/", _/binary>>, Location),
    <<"/books/", Id/binary>> = Location,
    {ok, Book} = books_json:decode(RespBody),
    ?assertEqual(binary_to_integer(Id), maps:get(<<"id">>, Book)),
    {Id, Book}.

%% Header names come back as byte lists and values as binaries; normalize
%% both sides before comparing.
header(Name, Headers) ->
    N = lower(Name),
    case [iolist_to_binary(V) || {K, V} <- Headers, lower(K) =:= N] of
        [V] -> V;
        [] -> undefined
    end.

lower(B) when is_binary(B) ->
    list_to_binary([lower_c(C) || <<C>> <= B]);
lower(L) when is_list(L) ->
    list_to_binary([lower_c(C) || C <- L]).

lower_c(C) when C >= $A, C =< $Z -> C + 32;
lower_c(C) -> C.

%% Decodes a RESPONSE body (may be a JSON object or array; books_json:decode/1
%% is for request bodies and only accepts objects).
decode_json(Body) ->
    json:decode(Body).

%% -- tests ------------------------------------------------------------------

health_check_test(Ctx) ->
    {200, _Headers, Body} = http(get, Ctx, "/health"),
    ?assertEqual(#{<<"status">> => <<"ok">>}, decode_json(Body)).

create_book_test(Ctx) ->
    Body = books_json:encode(#{
        <<"title">> => <<"The Hobbit">>,
        <<"author">> => <<"J. R. R. Tolkien">>,
        <<"year">> => 1937,
        <<"isbn">> => <<"978-0261103283">>
    }),
    {201, Headers, RespBody} = http(post, Ctx, "/books", Body),
    Location = header(<<"location">>, Headers),
    ?assertMatch(<<"/books/", _/binary>>, Location),
    <<"/books/", Id/binary>> = Location,
    Created = decode_json(RespBody),
    ?assertEqual(#{
        <<"id">> => binary_to_integer(Id),
        <<"title">> => <<"The Hobbit">>,
        <<"author">> => <<"J. R. R. Tolkien">>,
        <<"year">> => 1937,
        <<"isbn">> => <<"978-0261103283">>
    }, Created),
    %% The book can be read back by its new ID.
    {200, _Headers2, Body2} = http(get, Ctx, <<"/books/", Id/binary>>),
    ?assertEqual(Created, decode_json(Body2)).

create_book_optional_fields_test(Ctx) ->
    Body = books_json:encode(#{<<"title">> => <<"Minimal">>, <<"author">> => <<"Someone">>}),
    {201, _Headers, RespBody} = http(post, Ctx, "/books", Body),
    Created = decode_json(RespBody),
    ?assertEqual(null, maps:get(<<"year">>, Created)),
    ?assertEqual(null, maps:get(<<"isbn">>, Created)).

create_book_coerces_year_test(Ctx) ->
    Body = books_json:encode(#{
        <<"title">> => <<"Typed Year">>,
        <<"author">> => <<"A">>,
        <<"year">> => <<"1999">>
    }),
    {201, _Headers, RespBody} = http(post, Ctx, "/books", Body),
    ?assertEqual(1999, maps:get(<<"year">>, decode_json(RespBody))).

create_book_requires_title_test(Ctx) ->
    {400, _Headers, Body} = http(post, Ctx, "/books", books_json:encode(#{<<"author">> => <<"X">>})),
    ?assertMatch(#{<<"error">> := _}, decode_json(Body)).

create_book_requires_author_test(Ctx) ->
    {400, _Headers, Body} = http(post, Ctx, "/books", books_json:encode(#{<<"title">> => <<"X">>})),
    ?assertMatch(#{<<"error">> := _}, decode_json(Body)).

create_book_rejects_blank_title_test(Ctx) ->
    Body = books_json:encode(#{<<"title">> => <<"   ">>, <<"author">> => <<"X">>}),
    {400, _Headers, RespBody} = http(post, Ctx, "/books", Body),
    ?assertMatch(#{<<"error">> := _}, decode_json(RespBody)).

create_book_rejects_invalid_json_test(Ctx) ->
    {400, _Headers, RespBody} = http(post, Ctx, "/books", <<"{not valid json">>),
    ?assertMatch(#{<<"error">> := _}, decode_json(RespBody)).

create_book_rejects_non_object_test(Ctx) ->
    {400, _Headers, RespBody} = http(post, Ctx, "/books", <<"[1,2,3]">>),
    ?assertMatch(#{<<"error">> := _}, decode_json(RespBody)).

list_books_test(Ctx) ->
    {_, _} = create_book(Ctx, <<"Book One">>, <<"Alice">>),
    {_, _} = create_book(Ctx, <<"Book Two">>, <<"Bob">>),
    {200, _Headers, Body} = http(get, Ctx, "/books"),
    List = decode_json(Body),
    ?assert(is_list(List)),
    ?assert(length(List) >= 2),
    Titles = [maps:get(<<"title">>, B) || B <- List],
    ?assert(lists:member(<<"Book One">>, Titles)),
    ?assert(lists:member(<<"Book Two">>, Titles)).

filter_books_by_author_test(Ctx) ->
    {_, _} = create_book(Ctx, <<"Filter Alice">>, <<"Alice">>),
    {_, _} = create_book(Ctx, <<"Filter Bob">>, <<"Bob">>),
    %% The filter is a case-insensitive substring match.
    {200, _Headers, Body} = http(get, Ctx, "/books?author=alice"),
    List = decode_json(Body),
    ?assert(length(List) >= 1),
    Titles = [maps:get(<<"title">>, B) || B <- List],
    ?assert(lists:member(<<"Filter Alice">>, Titles)),
    ?assertNot(lists:member(<<"Filter Bob">>, Titles)),
    %% Every returned book actually matches the filter.
    ?assertEqual(
        [],
        [T || #{<<"title">> := T, <<"author">> := A} <- List,
              binary:match(lower(A), <<"alice">>) =:= nomatch]
    ).

get_missing_book_test(Ctx) ->
    {404, _Headers, Body} = http(get, Ctx, "/books/999999"),
    ?assertMatch(#{<<"error">> := _}, decode_json(Body)).

get_book_with_non_numeric_id_test(Ctx) ->
    {404, _Headers, _Body} = http(get, Ctx, "/books/not-a-number").

update_book_test(Ctx) ->
    {Id, _} = create_book(Ctx, <<"Original">>, <<"Original Author">>),
    Body = books_json:encode(#{
        <<"title">> => <<"Updated">>,
        <<"author">> => <<"Updated Author">>,
        <<"year">> => 2020,
        <<"isbn">> => <<"111-222333444">>
    }),
    {200, _Headers, RespBody} = http(put, Ctx, <<"/books/", Id/binary>>, Body),
    Updated = decode_json(RespBody),
    ?assertEqual(<<"Updated">>, maps:get(<<"title">>, Updated)),
    ?assertEqual(<<"Updated Author">>, maps:get(<<"author">>, Updated)),
    ?assertEqual(2020, maps:get(<<"year">>, Updated)),
    %% The update is visible on subsequent reads.
    {200, _Headers2, Body2} = http(get, Ctx, <<"/books/", Id/binary>>),
    ?assertEqual(Updated, decode_json(Body2)).

update_book_partial_test(Ctx) ->
    %% PUT merges: only the provided fields change.
    {Id, _} = create_book(Ctx, <<"Partial Orig">>, <<"Keep Me">>),
    Body = books_json:encode(#{<<"title">> => <<"Partial New">>}),
    {200, _Headers, RespBody} = http(put, Ctx, <<"/books/", Id/binary>>, Body),
    Updated = decode_json(RespBody),
    ?assertEqual(<<"Partial New">>, maps:get(<<"title">>, Updated)),
    ?assertEqual(<<"Keep Me">>, maps:get(<<"author">>, Updated)).

update_missing_book_test(Ctx) ->
    Body = books_json:encode(#{<<"title">> => <<"Ghost">>, <<"author">> => <<"Nobody">>}),
    {404, _Headers, RespBody} = http(put, Ctx, "/books/999998", Body),
    ?assertMatch(#{<<"error">> := _}, decode_json(RespBody)).

update_book_rejects_bad_payload_test(Ctx) ->
    {Id, _} = create_book(Ctx, <<"Valid">>, <<"Author">>),
    Body = books_json:encode(#{<<"title">> => 42}),
    {400, _Headers, RespBody} = http(put, Ctx, <<"/books/", Id/binary>>, Body),
    ?assertMatch(#{<<"error">> := _}, decode_json(RespBody)).

delete_book_test(Ctx) ->
    {Id, _} = create_book(Ctx, <<"Doomed">>, <<"Author">>),
    {204, _Headers, Body} = http(delete, Ctx, <<"/books/", Id/binary>>),
    ?assertEqual(<<>>, Body),
    %% Gone: subsequent reads and deletes 404.
    {404, _Headers2, _} = http(get, Ctx, <<"/books/", Id/binary>>),
    {404, _Headers3, _} = http(delete, Ctx, <<"/books/", Id/binary>>).

unknown_route_test(Ctx) ->
    {404, _Headers, _Body} = http(get, Ctx, "/nope").

method_not_allowed_test(Ctx) ->
    %% Wrong method on the collection route.
    {405, Headers1, _} = http(put, Ctx, "/books", books_json:encode(#{})),
    ?assertEqual(<<"GET, POST">>, header(<<"allow">>, Headers1)),
    %% Wrong method on the item route.
    {405, Headers2, _} = http(post, Ctx, "/books/1", books_json:encode(#{})),
    ?assertEqual(<<"GET, PUT, DELETE">>, header(<<"allow">>, Headers2)).