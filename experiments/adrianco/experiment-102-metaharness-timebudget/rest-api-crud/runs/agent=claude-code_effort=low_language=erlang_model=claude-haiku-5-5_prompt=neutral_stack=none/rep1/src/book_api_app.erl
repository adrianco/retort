%%% @doc OTP application entry point. Starts the Cowboy listener with the
%%% routing table and the supervision tree that owns the SQLite store.
-module(book_api_app).
-behaviour(application).

-export([start/2, stop/1]).

-define(LISTENER, book_http).

start(_StartType, _StartArgs) ->
    Port = application:get_env(book_api, port, 8080),
    DbPath = application:get_env(book_api, database, "books.db"),
    {ok, Sup} = book_api_sup:start_link(DbPath),
    Dispatch = cowboy_router:compile([
        {'_', [
            {"/health", book_health_handler, []},
            {"/books", book_books_handler, []},
            {"/books/:id", book_item_handler, []}
        ]}
    ]),
    {ok, _} = cowboy:start_clear(?LISTENER, [{port, Port}],
                                 #{env => #{dispatch => Dispatch}}),
    {ok, Sup}.

stop(_State) ->
    ok = cowboy:stop_listener(?LISTENER),
    ok.
