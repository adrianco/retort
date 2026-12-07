-module(books_api_app).

-behaviour(application).

-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    Port = application:get_env(books_api, port, 8080),
    StorageDir = application:get_env(books_api, storage_dir, default_storage_dir()),
    ok = books_store:init(StorageDir),
    books_api_sup:start_link(Port).

stop(_State) ->
    ok.

default_storage_dir() ->
    case os:getenv("HOME") of
        false -> "books_mnesia_data";
        Home -> filename:join([Home, ".books_api", "mnesia"])
    end.