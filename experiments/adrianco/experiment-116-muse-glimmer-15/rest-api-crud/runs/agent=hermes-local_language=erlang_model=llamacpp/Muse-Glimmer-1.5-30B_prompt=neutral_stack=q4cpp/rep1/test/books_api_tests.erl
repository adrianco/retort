-module(books_api_tests).
-include_lib("eunit/include/eunit.hrl").

%% ------------------------------------------------------------------
%% Fixture: start the app on an ephemeral port with a temp Mnesia dir
%% ------------------------------------------------------------------

setup() ->
    Dir = filename:join([os:getenv("TMPDIR", "/tmp"), "books-test-",
                         integer_to_list(erlang:unique_integer([positive, monotonic]))]),
    ok = filelib:ensure_dir(filename:join(Dir, "dummy")),
    _ = application:load(books),
    application:set_env(books, port, 0),
    application:set_env(books, mnesia_dir, Dir),
    {ok, _} = application:ensure_all_started(books),
    Port = wait_for_port(books_listener, 100),
    ok = books_store:clear_all(),
    Port.

teardown(_Port) ->
    _ = application:stop(books),
    case application:get_env(books, mnesia_dir) of
        {ok, Dir} when is_list(Dir) -> _ = file:del_dir_r(Dir);
        _ -> ok
    end,
    ok.

wait_for_port(_Ref, 0) -> error(listener_not_started);
wait_for_port(Ref, Retries) ->
    try ranch:get_port(Ref) of
        Port when is_integer(Port), Port > 0 -> Port
    catch
        _:_ -> timer:sleep(50), wait_for_port(Ref, Retries - 1)
    end.

%% ------------------------------------------------------------------
%% HTTP helpers
%% ------------------------------------------------------------------

base(Port) -> "http://127.0.0.1:" ++ integer_to_list(Port).

req(Port, Method, Path, Body) ->
    Url = base(Port) ++ Path,
    Request = case Method of
                  get -> {Url, []};
                  _ -> {Url, [], "application/json", Body}
              end,
    {ok, {{_, Status, _}, _Headers, RespBody}} =
        httpc:request(Method, Request, [], [{body_format, binary}]),
    {Status, RespBody}.

get(Port, Path) -> req(Port, get, Path, <<>>).
post_json(Port, Path, Term) -> req(Port, post, Path, json:encode(Term)).
put_json(Port, Path, Term) -> req(Port, put, Path, json:encode(Term)).
del(Port, Path) -> req(Port, delete, Path, <<>>).

decode(Body) -> json:decode(Body).

seed(Port) ->
    {201, Body} = post_json(Port, "/books",
                            #{<<"title">> => <<"Dune">>, <<"author">> => <<"Frank Herbert">>,
                              <<"year">> => 1965, <<"isbn">> => <<"978-0441172719">>}),
    decode(Body).

%% ------------------------------------------------------------------
%% Tests
%% ------------------------------------------------------------------

books_api_test_() ->
    {setup, fun setup/0, fun teardown/1, {with,
         [fun health_returns_ok/1,
         fun create_book_returns_201/1,
         fun create_validation_errors/1,
         fun list_and_author_filter/1,
         fun get_single_and_404/1,
         fun update_book/1,
         fun delete_book/1,
         fun data_persists_across_restart/1]}}.

health_returns_ok(Port) ->
    ok = books_store:clear_all(),
    {200, Body} = get(Port, "/health"),
    ?assertEqual(#{<<"status">> => <<"ok">>}, decode(Body)).

create_book_returns_201(Port) ->
    ok = books_store:clear_all(),
    {201, Body} = post_json(Port, "/books",
                            #{<<"title">> => <<"Dune">>, <<"author">> => <<"Frank Herbert">>,
                              <<"year">> => 1965, <<"isbn">> => <<"978-0441172719">>}),
    Book = decode(Body),
    ?assertEqual(1, maps:get(<<"id">>, Book)),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, Book)),
    ?assertEqual(<<"Frank Herbert">>, maps:get(<<"author">>, Book)),
    ?assertEqual(1965, maps:get(<<"year">>, Book)),
    ?assertEqual(<<"978-0441172719">>, maps:get(<<"isbn">>, Book)).

create_validation_errors(Port) ->
    ok = books_store:clear_all(),
    {400, _} = post_json(Port, "/books", #{<<"author">> => <<"Someone">>}),
    {400, _} = post_json(Port, "/books", #{<<"title">> => <<"No Author">>}),
    {400, _} = post_json(Port, "/books", #{<<"title">> => <<"">>, <<"author">> => <<"A">>}),
    {400, _} = post_json(Port, "/books", #{<<"title">> => <<"T">>, <<"author">> => <<"A">>,
                                           <<"year">> => <<"1965">>}),
    {400, _} = req(Port, post, "/books", <<"{not json">>),
    %% Nothing invalid was stored.
    {200, EmptyBody} = get(Port, "/books"),
    ?assertEqual([], decode(EmptyBody)).

list_and_author_filter(Port) ->
    ok = books_store:clear_all(),
    _ = seed(Port),
    {201, _} = post_json(Port, "/books",
                         #{<<"title">> => <<"The Hobbit">>, <<"author">> => <<"J.R.R. Tolkien">>,
                           <<"year">> => 1937}),
    {200, AllBody} = get(Port, "/books"),
    ?assertEqual(2, length(decode(AllBody))),
    {200, FilteredBody} = get(Port, "/books?author=herbert"),
    Filtered = decode(FilteredBody),
    ?assertEqual(1, length(Filtered)),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, hd(Filtered))),
    {200, EmptyBody} = get(Port, "/books?author=Nobody"),
    ?assertEqual([], decode(EmptyBody)).

get_single_and_404(Port) ->
    ok = books_store:clear_all(),
    Book = seed(Port),
    Id = maps:get(<<"id">>, Book),
    {200, Body} = get(Port, "/books/" ++ integer_to_list(Id)),
    ?assertEqual(Book, decode(Body)),
    {404, _} = get(Port, "/books/9999").

update_book(Port) ->
    ok = books_store:clear_all(),
    Book = seed(Port),
    Id = maps:get(<<"id">>, Book),
    {200, Body} = put_json(Port, "/books/" ++ integer_to_list(Id),
                           #{<<"title">> => <<"Dune Messiah">>,
                             <<"author">> => <<"Frank Herbert">>, <<"year">> => 1969}),
    Updated = decode(Body),
    ?assertEqual(Id, maps:get(<<"id">>, Updated)),
    ?assertEqual(<<"Dune Messiah">>, maps:get(<<"title">>, Updated)),
    ?assertEqual(1969, maps:get(<<"year">>, Updated)),
    %% Validation applies to PUT too.
    {400, _} = put_json(Port, "/books/" ++ integer_to_list(Id), #{<<"author">> => <<"A">>}),
    {404, _} = put_json(Port, "/books/9999",
                        #{<<"title">> => <<"T">>, <<"author">> => <<"A">>}).

delete_book(Port) ->
    ok = books_store:clear_all(),
    Book = seed(Port),
    Id = maps:get(<<"id">>, Book),
    {204, <<>>} = del(Port, "/books/" ++ integer_to_list(Id)),
    {404, _} = get(Port, "/books/" ++ integer_to_list(Id)),
    {404, _} = del(Port, "/books/" ++ integer_to_list(Id)).

data_persists_across_restart(Port) ->
    ok = books_store:clear_all(),
    Book = seed(Port),
    Id = integer_to_list(maps:get(<<"id">>, Book)),
    _ = application:stop(books),
    {ok, _} = application:ensure_all_started(books),
    NewPort = wait_for_port(books_listener, 100),
    {200, Body} = get(NewPort, "/books/" ++ Id),
    ?assertEqual(Book, decode(Body)),
    %% Leave the app running for teardown (it stops it again).
    Port.
