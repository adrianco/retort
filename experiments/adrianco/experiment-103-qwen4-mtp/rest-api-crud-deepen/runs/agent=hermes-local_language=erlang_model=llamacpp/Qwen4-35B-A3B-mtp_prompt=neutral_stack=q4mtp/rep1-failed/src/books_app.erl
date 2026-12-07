%% @doc Application entry point.
%%
%% Bootstraps Mnesia (the embedded database), builds the Cowboy dispatch, and
%% starts the supervision tree (id-counter store + HTTP listener).
-module(books_app).

-behaviour(application).

-export([
    start/2,
    stop/1,
    listener_port/0
]).

-include("books.hrl").

start(_StartType, _StartArgs) ->
    Port = application:get_env(books, port, 8080),
    MnesiaDir = application:get_env(books, mnesia_dir, default_mnesia_dir()),
    ok = bootstrap_mnesia(MnesiaDir),
    {ok, Sup} = books_sup:start_link(),
    Dispatch = cowboy_router:compile([{'_', [
        {"/health", books_handler, health},
        {"/books", books_handler, collection},
        {"/books/[id]", books_handler, item},
        {"/[...]", books_handler, catchall}
    ]}]),
    %% The listener is registered with (and supervised by) ranch's global
    %% supervisor, so it is started here rather than as a books_sup child.
    {ok, _Listener} = cowboy:start_clear(
        books_listener, [{port, Port}], #{env => #{dispatch => Dispatch}}
    ),
    {ok, Sup}.

stop(_State) ->
    %% Stop the Cowboy listener explicitly: it lives under ranch_sup, not
    %% books_sup, so it would otherwise leak the socket when the app stops.
    _ = cowboy:stop_listener(books_listener),
    ok.

%% @doc The TCP port the HTTP listener is bound to. Useful when the app was
%% started with port => 0 (ephemeral), as the test suite does.
-spec listener_port() -> inet:port_number().
listener_port() ->
    get_port_with_retry(100).

%% ------------------------------------------------------------------
%% Internal
%% ------------------------------------------------------------------

default_mnesia_dir() ->
    "books_data".

%% Mnesia must have its directory configured before the schema is created and
%% before the application starts. The app is loaded first so that set_env is
%% not overwritten by the .app file's (empty) env when it loads.
bootstrap_mnesia(Dir) ->
    ok = filelib:ensure_dir(filename:join(Dir, "dummy")),
    ok = application:load(mnesia),
    ok = application:set_env(mnesia, dir, Dir),
    case mnesia:create_schema([node()]) of
        ok -> ok;
        {error, {_, {already_exists, _}}} -> ok
    end,
    {ok, _Started} = application:ensure_all_started(mnesia),
    create_table(),
    ok = mnesia:wait_for_tables([book], 5000),
    ok.

create_table() ->
    case mnesia:create_table(book, [
        {attributes, record_info(fields, book)},
        {type, set},
        {disc_copies, [node()]}
    ]) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, book}} -> ok
    end.

%% ranch registers the listener ref asynchronously, so get_port can badarg
%% briefly right after start; retry for a short while.
get_port_with_retry(0) ->
    exit(listener_port_not_available);
get_port_with_retry(N) ->
    try ranch:get_port(books_listener) of
        P -> P
    catch
        error:badarg ->
            timer:sleep(20),
            get_port_with_retry(N - 1)
    end.