-module(books_sup).
-behaviour(supervisor).

-export([start_link/1, init/1]).

start_link(Args) ->
    supervisor:start_link({local, ?MODULE}, Args).

init([]) ->
    Child = {books_server, {books_server, start_link, []}, permanent, 5000, worker,
             [books_server]},
    {ok, {{one_for_one, 3, 10}, [Child]}}.
