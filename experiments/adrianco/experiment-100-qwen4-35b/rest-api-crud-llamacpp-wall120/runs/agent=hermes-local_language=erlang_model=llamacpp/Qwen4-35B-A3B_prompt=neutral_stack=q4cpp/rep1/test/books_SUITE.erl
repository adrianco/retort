-module(books_SUITE).

%% End-to-end integration tests: starts the real application (Mnesia +
%% Cowboy on an ephemeral port) and exercises every endpoint over HTTP
%% with httpc.

-compile([export_all, nowarn_export_all]).

-include_lib("common_test/include/ct.hrl").

all() ->
    [
        health_check,
        create_book,
        create_book_missing_title,
        create_book_missing_author,
        create_book_blank_title,
        create_book_invalid_json,
        create_book_empty_body,
        create_book_non_object_body,
        get_book_by_id,
        get_unknown_book,
        get_book_invalid_id,
        list_books,
        filter_by_author,
        update_book,
        update_book_validation_error,
        update_unknown_book,
        delete_book,
        delete_unknown_book,
        method_not_allowed
    ].

%% -- Suite / testcase fixtures --------------------------------------------------------------------------------------

init_per_suite(Config) ->
    case application:load(books) of
        ok ->
            ok;
        {error, {already_loaded, books}} ->
            ok
    end,
    %% Port 0 lets the OS pick a free port; the real port is read back
    %% from the ranch listener after startup.
    ok = application:set_env(books, port, 0),
    Dir = filename:join(tmp_dir(), "books_ct_mnesia_" ++ integer_to_list(erlang:unique_integer([monotonic, positive]))),
    ok = application:set_env(books, mnesia_dir, Dir),
    {ok, _Apps} = application:ensure_all_started(books),
    {ok, _} = application:ensure_all_started(inets),
    Port = ranch:get_port(books_http),
    ct:pal("books API listening on port ~p", [Port]),
    [{port, Port} | Config].

end_per_suite(_Config) ->
    _ = application:stop(books),
    ok.

%% Base temporary directory for test fixtures.
tmp_dir() ->
    case os:getenv("TMPDIR") of
        false ->
            "/tmp";
        "" ->
            "/tmp";
        Dir ->
            Dir
    end.

init_per_testcase(_Case, Config) ->
    ok = books_store:clear(),
    Config.

%% -- Test cases -----------------------------------------------------------------------------------------------------

health_check(Config) ->
    {200, _Headers, Body} = http_request(get, "/health", undefined, Config),
    assert_equal(#{<<"status">> => <<"ok">>}, decode(Body)).

create_book(Config) ->
    Body = jsx:encode(#{
        <<"title">> => <<"Dune">>,
        <<"author">> => <<"Frank Herbert">>,
        <<"year">> => 1965,
        <<"isbn">> => <<"978-0441013593">>
    }),
    {201, Headers, RespBody} = http_request(post, "/books", Body, Config),
    Book = decode(RespBody),
    assert_equal(<<"Dune">>, maps:get(<<"title">>, Book)),
    assert_equal(<<"Frank Herbert">>, maps:get(<<"author">>, Book)),
    assert_equal(1965, maps:get(<<"year">>, Book)),
    assert_equal(<<"978-0441013593">>, maps:get(<<"isbn">>, Book)),
    Id = maps:get(<<"id">>, Book),
    true = is_integer(Id),
    assert_equal(list_to_binary(io_lib:format("/books/~b", [Id])), resp_header(<<"location">>, Headers)).

create_book_missing_title(Config) ->
    Body = jsx:encode(#{<<"author">> => <<"Someone">>}),
    {400, _Headers, RespBody} = http_request(post, "/books", Body, Config),
    assert_equal(#{<<"error">> => <<"title is required">>}, decode(RespBody)).

create_book_missing_author(Config) ->
    Body = jsx:encode(#{<<"title">> => <<"Something">>}),
    {400, _Headers, RespBody} = http_request(post, "/books", Body, Config),
    assert_equal(#{<<"error">> => <<"author is required">>}, decode(RespBody)).

create_book_blank_title(Config) ->
    Body = jsx:encode(#{<<"title">> => <<"   ">>, <<"author">> => <<"Someone">>}),
    {400, _Headers, RespBody} = http_request(post, "/books", Body, Config),
    assert_equal(#{<<"error">> => <<"title is required">>}, decode(RespBody)).

create_book_invalid_json(Config) ->
    {400, _Headers, RespBody} = http_request(post, "/books", <<"{not valid json">>, Config),
    assert_equal(#{<<"error">> => <<"invalid JSON body">>}, decode(RespBody)).

create_book_empty_body(Config) ->
    {400, _Headers, RespBody} = http_request(post, "/books", undefined, Config),
    assert_equal(#{<<"error">> => <<"request body is required">>}, decode(RespBody)).

create_book_non_object_body(Config) ->
    {400, _Headers, RespBody} = http_request(post, "/books", jsx:encode([1, 2, 3]), Config),
    assert_equal(#{<<"error">> => <<"request body must be a JSON object">>}, decode(RespBody)).

get_book_by_id(Config) ->
    Id = create_book(Config, #{
        <<"title">> => <<"EMF">>,
        <<"author">> => <<"William F. Wu">>,
        <<"year">> => 1977
    }),
    Path = book_path(Id),
    {200, _Headers, RespBody} = http_request(get, Path, undefined, Config),
    Book = decode(RespBody),
    assert_equal(Id, maps:get(<<"id">>, Book)),
    assert_equal(<<"EMF">>, maps:get(<<"title">>, Book)),
    assert_equal(1977, maps:get(<<"year">>, Book)),
    assert_equal(null, maps:get(<<"isbn">>, Book)).

get_unknown_book(Config) ->
    {404, _Headers, RespBody} = http_request(get, "/books/999999", undefined, Config),
    assert_equal(#{<<"error">> => <<"book not found">>}, decode(RespBody)).

get_book_invalid_id(Config) ->
    {400, _Headers, RespBody} = http_request(get, "/books/not-a-number", undefined, Config),
    assert_equal(#{<<"error">> => <<"invalid book id">>}, decode(RespBody)).

list_books(Config) ->
    Id1 = create_book(Config, #{<<"title">> => <<"A">>, <<"author">> => <<"Alpha">>}),
    Id2 = create_book(Config, #{<<"title">> => <<"B">>, <<"author">> => <<"Beta">>}),
    {200, _Headers, RespBody} = http_request(get, "/books", undefined, Config),
    Books = decode(RespBody),
    assert_equal(2, length(Books)),
    assert_equal([Id1, Id2], [maps:get(<<"id">>, B) || B <- Books]).

filter_by_author(Config) ->
    create_book(Config, #{<<"title">> => <<"Dune">>, <<"author">> => <<"Frank Herbert">>}),
    create_book(Config, #{<<"title">> => <<"Dune Messiah">>, <<"author">> => <<"Frank Herbert">>}),
    create_book(Config, #{<<"title">> => <<"Solaris">>, <<"author">> => <<"Stanislaw Lem">>}),
    {200, _H1, Body1} = http_request(get, "/books?author=herbert", undefined, Config),
    Books1 = decode(Body1),
    assert_equal(2, length(Books1)),
    assert_equal(true, lists:all(fun(B) -> maps:get(<<"author">>, B) =:= <<"Frank Herbert">> end, Books1)),
    %% case-insensitive
    {200, _H2, Body2} = http_request(get, "/books?author=FRANK", undefined, Config),
    assert_equal(2, length(decode(Body2))),
    %% no match
    {200, _H3, Body3} = http_request(get, "/books?author=nobody", undefined, Config),
    assert_equal([], decode(Body3)).

update_book(Config) ->
    Id = create_book(Config, #{
        <<"title">> => <<"Old Title">>,
        <<"author">> => <<"Old Author">>,
        <<"year">> => 2000
    }),
    Path = book_path(Id),
    UpdateBody = jsx:encode(#{
        <<"title">> => <<"New Title">>,
        <<"author">> => <<"New Author">>,
        <<"year">> => 2024,
        <<"isbn">> => <<"1234567890">>
    }),
    {200, _Headers, RespBody} = http_request(put, Path, UpdateBody, Config),
    Book = decode(RespBody),
    assert_equal(Id, maps:get(<<"id">>, Book)),
    assert_equal(<<"New Title">>, maps:get(<<"title">>, Book)),
    assert_equal(<<"New Author">>, maps:get(<<"author">>, Book)),
    assert_equal(2024, maps:get(<<"year">>, Book)),
    assert_equal(<<"1234567890">>, maps:get(<<"isbn">>, Book)),
    %% the change must have persisted
    {200, _H2, RespBody2} = http_request(get, Path, undefined, Config),
    assert_equal(<<"New Title">>, maps:get(<<"title">>, decode(RespBody2))).

update_book_validation_error(Config) ->
    Id = create_book(Config, #{<<"title">> => <<"T">>, <<"author">> => <<"A">>}),
    Path = book_path(Id),
    {400, _Headers, RespBody} = http_request(put, Path, jsx:encode(#{<<"author">> => <<"A">>}), Config),
    assert_equal(#{<<"error">> => <<"title is required">>}, decode(RespBody)).

update_unknown_book(Config) ->
    Body = jsx:encode(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>}),
    {404, _Headers, RespBody} = http_request(put, "/books/999999", Body, Config),
    assert_equal(#{<<"error">> => <<"book not found">>}, decode(RespBody)).

delete_book(Config) ->
    Id = create_book(Config, #{<<"title">> => <<"T">>, <<"author">> => <<"A">>}),
    Path = book_path(Id),
    {204, _Headers, RespBody} = http_request(delete, Path, undefined, Config),
    assert_equal(<<>>, RespBody),
    %% gone now
    {404, _H2, _Body2} = http_request(get, Path, undefined, Config).

delete_unknown_book(Config) ->
    {404, _Headers, RespBody} = http_request(delete, "/books/999999", undefined, Config),
    assert_equal(#{<<"error">> => <<"book not found">>}, decode(RespBody)).

method_not_allowed(Config) ->
    %% POST is not an allowed method on /health
    {405, _Headers, _Body} = http_request(post, "/health", undefined, Config),
    ok.

%% -- Helpers ---------------------------------------------------------------------------------------------------------

create_book(Config, Params) ->
    Body = jsx:encode(Params),
    {201, _Headers, RespBody} = http_request(post, "/books", Body, Config),
    maps:get(<<"id">>, decode(RespBody)).

book_path(Id) ->
    io_lib:format("/books/~b", [Id]).

http_request(Method, Path, Body, Config) ->
    Port = ?config(port, Config),
    Url = lists:flatten(io_lib:format("http://127.0.0.1:~b~s", [Port, Path])),
    %% httpc rejects the 2-tuple request form for methods that carry a
    %% body (post/put/patch), so send an explicit empty body there.
    NeedsBody = Method =:= post orelse Method =:= put orelse Method =:= patch,
    Req = case {NeedsBody, Body} of
        {true, undefined} ->
            {Url, [], "application/json", <<>>};
        {_, undefined} ->
            {Url, []};
        {_, Bin} ->
            {Url, [], "application/json", Bin}
    end,
    case httpc:request(Method, Req, [], [{body_format, binary}]) of
        {ok, {{_Version, Status, _Reason}, Headers, RespBody}} ->
            {Status, Headers, iolist_to_binary([RespBody])};
        {error, Reason} ->
            ct:fail({http_request_failed, Method, Path, Reason})
    end.

decode(Body) ->
    jsx:decode(Body, [return_maps]).

resp_header(Name, Headers) ->
    N = lower(to_bin(Name)),
    Pairs = [{lower(to_bin(K)), to_bin(V)} || {K, V} <- Headers],
    case [V || {K, V} <- Pairs, K =:= N] of
        [V | _] ->
            V;
        [] ->
            undefined
    end.

to_bin(V) when is_binary(V) ->
    V;
to_bin(V) when is_list(V) ->
    iolist_to_binary(V);
to_bin(V) when is_integer(V) ->
    integer_to_binary(V).

lower(Bin) ->
    list_to_binary(string:lowercase(binary_to_list(Bin))).

assert_equal(Expected, Actual) ->
    case Expected =:= Actual of
        true ->
            ok;
        false ->
            ct:fail({assertion_failed, expected, Expected, actual, Actual})
    end.