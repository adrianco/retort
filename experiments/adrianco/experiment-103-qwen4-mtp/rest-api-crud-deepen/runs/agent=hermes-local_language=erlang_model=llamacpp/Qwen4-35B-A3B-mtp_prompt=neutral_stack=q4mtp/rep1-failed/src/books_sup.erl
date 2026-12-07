%% @doc Supervision tree for the book store (the id-counter gen_server).
%%
%% The Cowboy HTTP listener is intentionally NOT a child of this supervisor.
%% ranch registers every listener under its own global supervisor (ranch_sup),
%% so `cowboy:start_clear/3' returns a pid that is owned by ranch_sup and is
%% itself a supervisor. Claiming that pid as a books_sup child breaks shutdown
%% coordination and makes `application:stop/1' hang. The listener is therefore
%% started and stopped by books_app (and remains supervised by ranch_sup).
-module(books_sup).

-behaviour(supervisor).

-export([
    start_link/0,
    init/1
]).

start_link() ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, []).

init([]) ->
    StoreChild = #{
        id => books_store,
        start => {books_store, start_link, []},
        restart => permanent,
        shutdown => 5000,
        type => worker,
        modules => [books_store]
    },
    {ok, {#{strategy => one_for_one, intensity => 3, period => 60}, [StoreChild]}}.