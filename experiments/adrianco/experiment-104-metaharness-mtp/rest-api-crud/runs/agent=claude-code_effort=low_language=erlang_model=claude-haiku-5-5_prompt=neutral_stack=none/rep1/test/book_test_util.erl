%% Shared fixture: a fresh SQLite file per test, optionally with an HTTP listener.
-module(book_test_util).

-export([start_store/0, stop_store/1, start_http/0, stop_http/0, port/0]).

-define(LISTENER, book_http_test).

start_store() ->
    Path = filename:join(["/tmp",
                         "book_api_test_" ++
                         integer_to_list(erlang:unique_integer([positive])) ++ ".db"]),
    {ok, _} = book_store:start_link(Path),
    Path.

stop_store(Path) ->
    ok = gen_server:stop(book_store),
    _ = file:delete(Path),
    ok.

start_http() ->
    {ok, _} = cowboy:start_clear(?LISTENER, [{port, 0}],
                                 #{env => #{dispatch => book_api_app:dispatch()}}),
    ok.

stop_http() ->
    ok = cowboy:stop_listener(?LISTENER).

port() ->
    ranch:get_port(?LISTENER).
