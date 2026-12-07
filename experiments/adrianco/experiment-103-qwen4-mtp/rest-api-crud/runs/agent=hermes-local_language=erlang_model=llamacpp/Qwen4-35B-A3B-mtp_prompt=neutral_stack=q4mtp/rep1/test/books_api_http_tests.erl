-module(books_api_http_tests).

-include_lib("eunit/include/eunit.hrl").

%% End-to-end tests: a real Cowboy server bound to an ephemeral port,
%% exercised over real HTTP with httpc.

http_test_() ->
    {setup,
     fun start_server/0,
     fun(_Setup) -> ok end,
     {with,
      [fun health_endpoint/1,
       fun create_and_fetch_book/1,
       fun create_rejects_invalid_input/1,
       fun lists_all_books/1,
       fun filters_by_author/1,
       fun get_missing_book_returns_404/1,
       fun update_book/1,
       fun delete_book/1,
       fun unknown_routes_and_methods/1]}}.

start_server() ->
    application:ensure_all_started(inets),
    %% set_env must happen AFTER load and BEFORE start, or the .app file's
    %% env overwrites it.
    ok = application:load(books_api),
    ok = application:set_env(books_api, port, 0),
    ok = application:set_env(books_api, storage_dir,
                             filename:join([tmp_dir(), "books_api_http_test_mnesia"])),
    {ok, _Apps} = application:ensure_all_started(books_api),
    Port = wait_for_port(books_listener, 100),
    ok = books_store:reset(),
    io_lib:format("http://127.0.0.1:~p", [Port]).

%% The listener address is registered by ranch asynchronously after
%% cowboy:start_clear/3 returns, so poll briefly instead of assuming.
wait_for_port(_Ref, 0) ->
    erlang:error({listener_not_started, _Ref});
wait_for_port(Ref, Attempts) ->
    Port = try ranch:get_port(Ref) catch error:badarg -> undefined end,
    case Port of
        P when is_integer(P) -> P;
        undefined ->
            timer:sleep(50),
            wait_for_port(Ref, Attempts - 1)
    end.

tmp_dir() ->
    case os:getenv("TMPDIR") of
        false -> "/tmp";
        Dir -> Dir
    end.

%% ---- tests ------------------------------------------------------------

health_endpoint(Base) ->
    {200, Headers, Body} = request(get, Base ++ "/health"),
    ?assertEqual(<<"application/json">>, header(Headers, <<"content-type">>)),
    ?assertEqual(#{<<"status">> => <<"ok">>}, json:decode(Body)),
    {405, _, _} = request(delete, Base ++ "/health").

create_and_fetch_book(Base) ->
    ok = books_store:reset(),
    Body = encode(#{<<"title">> => <<"The Left Hand of Darkness">>,
                    <<"author">> => <<"Ursula K. Le Guin">>,
                    <<"year">> => 1969,
                    <<"isbn">> => <<"9780441478125">>}),
    {201, Headers, RespBody} = request(post, Base ++ "/books", Body),
    ?assertEqual(<<"application/json">>, header(Headers, <<"content-type">>)),
    ?assertEqual(<<"/books/1">>, header(Headers, <<"location">>)),
    Book = json:decode(RespBody),
    ?assertEqual(1, maps:get(<<"id">>, Book)),
    ?assertEqual(<<"The Left Hand of Darkness">>, maps:get(<<"title">>, Book)),
    ?assertEqual(1969, maps:get(<<"year">>, Book)),
    {200, _, Resp2} = request(get, Base ++ "/books/1"),
    ?assertEqual(Book, json:decode(Resp2)).

create_rejects_invalid_input(Base) ->
    {400, _, B1} = request(post, Base ++ "/books",
                            encode(#{<<"author">> => <<"Nobody">>})),
    ?assertEqual(<<"title is required">>, maps:get(<<"error">>, json:decode(B1))),
    {400, _, B2} = request(post, Base ++ "/books",
                            encode(#{<<"title">> => <<"Nobody">>})),
    ?assertEqual(<<"author is required">>, maps:get(<<"error">>, json:decode(B2))),
    {400, _, _B3} = request(post, Base ++ "/books", <<"this is not json">>),
    {400, _, _B4} = request(post, Base ++ "/books", <<>>),
    {400, _, _B5} = request(post, Base ++ "/books", encode([1, 2, 3])).

lists_all_books(Base) ->
    ok = books_store:reset(),
    {201, _, _} = request(post, Base ++ "/books",
                          encode(#{<<"title">> => <<"One">>, <<"author">> => <<"Alice">>})),
    {201, _, _} = request(post, Base ++ "/books",
                          encode(#{<<"title">> => <<"Two">>, <<"author">> => <<"Bob">>})),
    {200, _, Body} = request(get, Base ++ "/books"),
    Books = json:decode(Body),
    ?assertEqual(2, length(Books)),
    ?assertEqual([<<"One">>, <<"Two">>], [maps:get(<<"title">>, B) || B <- Books]).

filters_by_author(Base) ->
    ok = books_store:reset(),
    request(post, Base ++ "/books",
            encode(#{<<"title">> => <<"Neuromancer">>, <<"author">> => <<"William Gibson">>})),
    request(post, Base ++ "/books",
            encode(#{<<"title">> => <<"Pattern Recognition">>, <<"author">> => <<"William Gibson">>})),
    request(post, Base ++ "/books",
            encode(#{<<"title">> => <<"American Gods">>, <<"author">> => <<"Neil Gaiman">>})),
    {200, _, Body} = request(get, Base ++ "/books?author=gibson"),
    ?assertEqual(2, length(json:decode(Body))),
    {200, _, Body2} = request(get, Base ++ "/books?author=NEIL"),
    ?assertEqual(1, length(json:decode(Body2))),
    {200, _, Body3} = request(get, Base ++ "/books?author="),
    ?assertEqual(3, length(json:decode(Body3))).

get_missing_book_returns_404(Base) ->
    {404, _, Body} = request(get, Base ++ "/books/99999"),
    ?assertEqual(<<"book not found">>, maps:get(<<"error">>, json:decode(Body))).

update_book(Base) ->
    ok = books_store:reset(),
    {201, _, _} = request(post, Base ++ "/books",
                          encode(#{<<"title">> => <<"Old">>, <<"author">> => <<"Auth">>})),
    {200, _, Body} = request(put, Base ++ "/books/1",
                              encode(#{<<"title">> => <<"Updated">>,
                                       <<"author">> => <<"Auth">>,
                                       <<"year">> => 2024})),
    Updated = json:decode(Body),
    ?assertEqual(1, maps:get(<<"id">>, Updated)),
    ?assertEqual(<<"Updated">>, maps:get(<<"title">>, Updated)),
    {200, _, Body2} = request(get, Base ++ "/books/1"),
    ?assertEqual(<<"Updated">>, maps:get(<<"title">>, json:decode(Body2))),
    {404, _, _} = request(put, Base ++ "/books/99",
                            encode(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>})),
    {400, _, _} = request(put, Base ++ "/books/1",
                            encode(#{<<"author">> => <<"Only author">>})).

delete_book(Base) ->
    ok = books_store:reset(),
    {201, _, _} = request(post, Base ++ "/books",
                          encode(#{<<"title">> => <<"Doomed">>, <<"author">> => <<"Auth">>})),
    {204, _, _Body} = request(delete, Base ++ "/books/1"),
    {404, _, _} = request(get, Base ++ "/books/1"),
    {404, _, _} = request(delete, Base ++ "/books/1"),
    {200, _, Body} = request(get, Base ++ "/books"),
    ?assertEqual(0, length(json:decode(Body))).

unknown_routes_and_methods(Base) ->
    {404, _, Body} = request(get, Base ++ "/nope"),
    ?assertMatch(#{<<"error">> := _}, json:decode(Body)),
    {405, _, _} = request(delete, Base ++ "/books"),
    {405, _, _} = request(put, Base ++ "/health").

%% ---- HTTP helpers -----------------------------------------------------

request(Method, Url) ->
    request(Method, Url, <<>>).

request(Method, Url, Body) ->
    %% inets 9.x check_request/3: bodyless methods (get/head/options/trace)
    %% require the 2-tuple {Url, Headers}; post/put/patch/delete require the
    %% 4-tuple {Url, Headers, ContentType, Body}.
    HttpRequest = case Method of
        M when M == get; M == head; M == options; M == trace ->
            {Url, []};
        M when M == post; M == put; M == patch; M == delete ->
            %% ContentType MUST be a list (string), not a binary:
            %% check_request/3 guards on is_list(ContentType).
            {Url, [], "application/json", Body}
    end,
    {ok, {{_, Status, _}, Headers, RespBody}} =
        httpc:request(Method, HttpRequest, [], [{body_format, binary}]),
    {Status, Headers, RespBody}.

encode(Map) ->
    iolist_to_binary(json:encode(Map)).

%% httpc returns header names as byte lists with arbitrary casing;
%% normalise before comparing.
header(Headers, Name) ->
    Target = string:to_lower(binary_to_list(Name)),
    case [iolist_to_binary(V)
          || {K, V} <- Headers,
             string:to_lower(binary_to_list(iolist_to_binary(K))) =:= Target] of
        [V | _] -> V;
        [] -> undefined
    end.