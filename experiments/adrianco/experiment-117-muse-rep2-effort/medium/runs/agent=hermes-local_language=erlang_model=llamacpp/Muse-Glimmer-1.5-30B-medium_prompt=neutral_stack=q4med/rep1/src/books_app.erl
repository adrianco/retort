-module(books_app).
-behaviour(application).

-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    Dispatch = cowboy_router:compile([{'_', [
        {"/health", books_handler, #{}},
        {"/books", books_handler, #{}},
        {"/books/[:id]", books_handler, #{}},
        {"/[...]", books_handler, #{}}
    ]}]),
    Port = application:get_env(books, port, 8080),
    {ok, _} = cowboy:start_clear(books_listener, [{port, Port}], #{env => #{dispatch => Dispatch}}),
    {ok, Sup} = supervisor:start_link({local, books_sup}, books_sup, []),
    {ok, Sup}.

stop(_State) ->
    _ = cowboy:stop_listener(books_listener),
    _ = mnesia:stop(),
    ok.
