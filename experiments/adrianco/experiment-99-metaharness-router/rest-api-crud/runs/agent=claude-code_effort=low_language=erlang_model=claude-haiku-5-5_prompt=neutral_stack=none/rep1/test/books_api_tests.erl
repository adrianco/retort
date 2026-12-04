-module(books_api_tests).

-include_lib("eunit/include/eunit.hrl").

%% Each test gets a fresh dets file, store, and HTTP listener on a random port.

api_test_() ->
    {foreach, fun setup/0, fun cleanup/1,
     [
      fun create_and_fetch/1,
      fun create_rejects_missing_title_and_author/1,
      fun create_rejects_invalid_json/1,
      fun list_filters_by_author/1,
      fun update_replaces_book/1,
      fun delete_removes_book/1,
      fun bad_ids_and_routes/1,
      fun http_health_check/1,
      fun http_crud_roundtrip/1
     ]}.

setup() ->
    File = filename:join(
             case os:getenv("TMPDIR") of false -> "/tmp"; D -> D end,
             "books_test_" ++ integer_to_list(erlang:unique_integer([positive])) ++ ".dets"),
    {ok, Store} = books_store:start_link(File),
    {ok, Http} = books_http:start_link(0),
    unlink(Store),
    unlink(Http),
    {ok, _} = application:ensure_all_started(inets),
    {Store, Http, File}.

cleanup({Store, Http, File}) ->
    gen_server:stop(Http),
    gen_server:stop(Store),
    file:delete(File).

%% Helpers

call(Method, Path, Body) ->
    Segments = binary:split(Path, <<"/">>, [global, trim_all]),
    books_api:handle(Method, Segments, #{}, Body).

json_body(Map) ->
    iolist_to_binary(json:encode(Map)).

book_json(Title, Author) ->
    json_body(#{<<"title">> => Title, <<"author">> => Author,
                <<"year">> => 1965, <<"isbn">> => <<"978-0441172719">>}).

url(Path) ->
    "http://127.0.0.1:" ++ integer_to_list(books_http:port()) ++ binary_to_list(Path).

http(get, Path) ->
    {ok, {{_, Status, _}, _, Body}} =
        httpc:request(get, {url(Path), []}, [], [{body_format, binary}]),
    {Status, Body};
http(delete, Path) ->
    {ok, {{_, Status, _}, _, Body}} =
        httpc:request(delete, {url(Path), []}, [], [{body_format, binary}]),
    {Status, Body};
http(Method, {Path, Body}) ->
    {ok, {{_, Status, _}, _, Resp}} =
        httpc:request(Method, {url(Path), [], "application/json", Body}, [],
                      [{body_format, binary}]),
    {Status, Resp}.

%% Tests

create_and_fetch(_) ->
    fun() ->
        {201, Created} = call(<<"POST">>, <<"/books">>, book_json(<<"Dune">>, <<"Herbert">>)),
        #{id := Id, title := <<"Dune">>, author := <<"Herbert">>, year := 1965} = Created,
        {200, Fetched} = call(<<"GET">>, <<"/books/", (integer_to_binary(Id))/binary>>, <<>>),
        ?assertEqual(Created, Fetched)
    end.

create_rejects_missing_title_and_author(_) ->
    fun() ->
        {422, #{details := Details}} =
            call(<<"POST">>, <<"/books">>, json_body(#{<<"year">> => 1999})),
        Fields = lists:sort([F || #{field := F} <- Details]),
        ?assertEqual([author, title], Fields),
        {422, _} = call(<<"POST">>, <<"/books">>,
                        json_body(#{<<"title">> => <<"   ">>, <<"author">> => <<"X">>}))
    end.

create_rejects_invalid_json(_) ->
    fun() ->
        ?assertMatch({400, _}, call(<<"POST">>, <<"/books">>, <<"{not json">>))
    end.

list_filters_by_author(_) ->
    fun() ->
        call(<<"POST">>, <<"/books">>, book_json(<<"A">>, <<"Ann">>)),
        call(<<"POST">>, <<"/books">>, book_json(<<"B">>, <<"Ann">>)),
        call(<<"POST">>, <<"/books">>, book_json(<<"C">>, <<"Bob">>)),
        {200, All} = call(<<"GET">>, <<"/books">>, <<>>),
        ?assertEqual(3, length(All)),
        {200, Ann} = books_api:handle(<<"GET">>, [<<"books">>], #{<<"author">> => <<"ann">>}, <<>>),
        ?assertEqual([<<"A">>, <<"B">>], [T || #{title := T} <- Ann])
    end.

update_replaces_book(_) ->
    fun() ->
        {201, #{id := Id}} = call(<<"POST">>, <<"/books">>, book_json(<<"Old">>, <<"Auth">>)),
        IdBin = integer_to_binary(Id),
        {200, #{title := <<"New">>, author := <<"Auth">>}} =
            call(<<"PUT">>, <<"/books/", IdBin/binary>>, book_json(<<"New">>, <<"Auth">>)),
        {404, _} = call(<<"PUT">>, <<"/books/999">>, book_json(<<"X">>, <<"Y">>)),
        {400, _} = call(<<"PUT">>, <<"/books/", IdBin/binary>>, <<"nope">>)
    end.

delete_removes_book(_) ->
    fun() ->
        {201, #{id := Id}} = call(<<"POST">>, <<"/books">>, book_json(<<"Gone">>, <<"Who">>)),
        IdBin = integer_to_binary(Id),
        ?assertMatch({204, undefined}, call(<<"DELETE">>, <<"/books/", IdBin/binary>>, <<>>)),
        ?assertMatch({404, _}, call(<<"GET">>, <<"/books/", IdBin/binary>>, <<>>)),
        ?assertMatch({404, _}, call(<<"DELETE">>, <<"/books/", IdBin/binary>>, <<>>))
    end.

bad_ids_and_routes(_) ->
    fun() ->
        ?assertMatch({404, _}, call(<<"GET">>, <<"/books/abc">>, <<>>)),
        ?assertMatch({404, _}, call(<<"GET">>, <<"/books/0">>, <<>>)),
        ?assertMatch({405, _}, call(<<"PATCH">>, <<"/books">>, <<>>)),
        ?assertMatch({404, _}, call(<<"GET">>, <<"/nowhere">>, <<>>))
    end.

http_health_check(_) ->
    fun() ->
        ?assertEqual({200, <<"{\"status\":\"ok\"}">>}, http(get, <<"/health">>))
    end.

http_crud_roundtrip(_) ->
    fun() ->
        {201, Created} = http(post, {<<"/books">>, book_json(<<"Neuromancer">>, <<"Gibson">>)}),
        #{<<"id">> := Id, <<"title">> := <<"Neuromancer">>} = json:decode(Created),
        IdBin = integer_to_binary(Id),
        {200, Listed} = http(get, <<"/books?author=gibson">>),
        ?assertMatch([#{<<"title">> := <<"Neuromancer">>}], json:decode(Listed)),
        {200, _} = http(put, {<<"/books/", IdBin/binary>>,
                              book_json(<<"Count Zero">>, <<"Gibson">>)}),
        {200, Got} = http(get, <<"/books/", IdBin/binary>>),
        ?assertMatch(#{<<"title">> := <<"Count Zero">>}, json:decode(Got)),
        ?assertEqual({204, <<>>}, http(delete, <<"/books/", IdBin/binary>>)),
        ?assertMatch({404, _}, http(get, <<"/books/", IdBin/binary>>)),
        ?assertMatch({400, _}, http(post, {<<"/books">>, <<"garbage">>}))
    end.
