-module(books_app).

%% Application callback for the book collection REST API.
%%
%% Mnesia is deliberately NOT listed as an application dependency: it
%% must not be started before the schema exists, so books_store:init/0
%% bootstraps it (schema + table + ID counter) before the HTTP listener
%% comes up.

-behaviour(application).

-export([start/2]).
-export([stop/1]).

start(_StartType, _StartArgs) ->
    case books_store:init() of
        ok ->
            books_sup:start_link();
        {error, Reason} ->
            {error, Reason}
    end.

stop(_State) ->
    ok.