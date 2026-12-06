%% @doc Application callback for the books API.
%%
%% Starts the Mnesia-backed store (with an explicit schema directory)
%% and the Cowboy HTTP listener under `books_sup'.
-module(books_api_app).

-behaviour(application).

-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    Port = port(),
    MnesiaDir = mnesia_dir(),
    case books_store:init(MnesiaDir) of
        ok ->
            case books_sup:start_link(Port, dispatch()) of
                {ok, Sup} -> {ok, Sup};
                Error -> Error
            end;
        {error, Reason} ->
            {error, {store_init_failed, Reason}}
    end.

stop(_State) ->
    %% The supervisor shuts the listener down; Mnesia is left running
    %% (it is shared infrastructure and may serve other components).
    ok.

%% --------------------------------------------------------------------
%% Internal
%% --------------------------------------------------------------------

dispatch() ->
    cowboy_router:compile([
        {'_', [
            {"/books", books_handler, []},
            {"/books/:id", books_handler, []},
            {"/health", books_handler, []},
            {'_', books_handler, []}
        ]}
    ]).

%% Port: environment variable wins over application env, which wins
%% over the default.
port() ->
    case os:getenv("BOOKS_API_PORT") of
        false ->
            case application:get_env(books_api, port) of
                {ok, Port} when is_integer(Port), Port > 0 -> Port;
                _Other -> 8080
            end;
        Str ->
            case string:to_integer(Str) of
                {Port, ""} when is_integer(Port), Port > 0 -> Port;
                _Other -> erlang:error({invalid_book_api_port, Str})
            end
    end.

mnesia_dir() ->
    case os:getenv("BOOKS_API_MNESIA_DIR") of
        false ->
            case application:get_env(books_api, mnesia_dir) of
                {ok, Dir} when is_list(Dir), Dir =/= [] -> Dir;
                _Other -> "books_data"
            end;
        Dir ->
            Dir
    end.