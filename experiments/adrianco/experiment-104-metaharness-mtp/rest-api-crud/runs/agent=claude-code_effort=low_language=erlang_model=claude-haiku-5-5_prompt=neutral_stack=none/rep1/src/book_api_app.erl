-module(book_api_app).
-behaviour(application).

-export([start/2, stop/1, dispatch/0]).

start(_StartType, _StartArgs) ->
    DbPath = application:get_env(book_api, db_path, "books.db"),
    Port = application:get_env(book_api, port, 8080),
    {ok, Sup} = book_api_sup:start_link(DbPath),
    {ok, _} = cowboy:start_clear(book_http, [{port, Port}],
                                 #{env => #{dispatch => dispatch()}}),
    {ok, Sup}.

stop(_State) ->
    ok = cowboy:stop_listener(book_http),
    ok.

%% Route table shared by the application and the test suite.
dispatch() ->
    cowboy_router:compile([
        {'_', [
            {"/health", book_health_handler, []},
            {"/books", book_collection_handler, []},
            {"/books/:id", book_item_handler, []}
        ]}
    ]).
