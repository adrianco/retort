-module(books_sup).
-behaviour(supervisor).

-export([start_link/0, init/1]).

start_link() -> supervisor:start_link({local, ?MODULE}, ?MODULE, []).

init([]) ->
    Child = #{id => books_store, start => {books_store, start_link, []},
              restart => permanent, shutdown => 5000, type => worker, modules => [books_store]},
    {ok, {{one_for_one, 10, 10}, [Child]}}.
