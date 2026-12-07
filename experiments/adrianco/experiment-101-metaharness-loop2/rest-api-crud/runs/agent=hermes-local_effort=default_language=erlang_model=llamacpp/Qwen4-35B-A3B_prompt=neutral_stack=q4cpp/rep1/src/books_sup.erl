-module(books_sup).

-behaviour(supervisor).

-export([start_link/1]).

-export([init/1]).

%% -- supervisor API ---------------------------------------------------------

start_link(Port) ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, [Port]).

%% -- supervisor callbacks ---------------------------------------------------

init([Port]) ->
    SupFlags = #{
        strategy => one_for_all,
        intensity => 10,
        period => 60
    },
    ListenerChild = #{
        id => books_listener,
        start => {books_listener, start_link, [Port]},
        restart => permanent,
        shutdown => 5000,
        type => worker,
        modules => [books_listener]
    },
    {ok, {SupFlags, [ListenerChild]}}.