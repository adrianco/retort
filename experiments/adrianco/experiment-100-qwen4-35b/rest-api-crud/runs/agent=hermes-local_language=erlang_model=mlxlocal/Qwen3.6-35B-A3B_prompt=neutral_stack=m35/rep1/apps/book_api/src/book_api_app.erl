%%%-------------------------------------------------------------------
%% @doc book_api public API
%% @end
%%%-------------------------------------------------------------------

-module(book_api_app).

-behaviour(application).

-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    %% Initialize the database
    ok = book_db:init(),
    %% Start the supervisor
    book_api_sup:start_link().

stop(_State) ->
    book_db:close(),
    ok.

%% internal functions
