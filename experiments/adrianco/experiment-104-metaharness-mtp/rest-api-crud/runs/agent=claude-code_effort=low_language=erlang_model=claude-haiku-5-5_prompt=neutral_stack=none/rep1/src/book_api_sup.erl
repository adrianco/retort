-module(book_api_sup).
-behaviour(supervisor).

-export([start_link/1, init/1]).

start_link(DbPath) ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, DbPath).

init(DbPath) ->
    Flags = #{strategy => one_for_one, intensity => 5, period => 10},
    Child = #{id => book_store,
              start => {book_store, start_link, [DbPath]},
              restart => permanent,
              shutdown => 5000,
              type => worker,
              modules => [book_store]},
    {ok, {Flags, [Child]}}.
