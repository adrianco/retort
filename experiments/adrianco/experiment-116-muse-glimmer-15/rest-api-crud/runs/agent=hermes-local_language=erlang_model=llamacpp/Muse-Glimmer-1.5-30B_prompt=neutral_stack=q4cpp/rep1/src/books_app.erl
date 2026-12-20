-module(books_app).
-behaviour(application).

-export([start/2, stop/1]).

start(_StartType, _StartArgs) ->
    {ok, Pid} = supervisor:start_link({local, books_sup}, books_sup, []),
    {ok, Pid}.

stop(_State) ->
    ok.
