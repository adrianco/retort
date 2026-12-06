%% @doc Supervises the Cowboy HTTP listener.
-module(books_sup).

-behaviour(supervisor).

-export([start_link/2, init/1]).

start_link(Port, Dispatch) ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, [Port, Dispatch]).

init([Port, Dispatch]) ->
    Listener = #{
        id => books_listener,
        start => {cowboy, start_clear,
                  [books_listener, [{port, Port}], #{env => #{dispatch => Dispatch}}]},
        restart => permanent,
        shutdown => 5000,
        type => worker
    },
    {ok, {#{strategy => one_for_all, intensity => 5, period => 5}, [Listener]}}.