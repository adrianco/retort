-module(books_app).
-behaviour(application).
-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    Port = application:get_env(books, port, 8080),
    DbDir = application:get_env(books, db_dir, "MnesiaDir"),
    ok = books_store:init_db(DbDir),
    Dispatch = cowboy_router:compile(
                 [ {'_', [{"/health", books_handler, []},
                        {"/books", books_handler, []},
                        {"/books/[...]", books_handler, []}]}]),
    {ok, _} = cowboy:start_clear(books_listener, [{port, Port}], #{env => #{dispatch => Dispatch}}),
    supervisor:start_link({local, books_sup}, books_sup, []).

stop(_State) ->
    _ = cowboy:stop_listener(books_listener),
    ok.
