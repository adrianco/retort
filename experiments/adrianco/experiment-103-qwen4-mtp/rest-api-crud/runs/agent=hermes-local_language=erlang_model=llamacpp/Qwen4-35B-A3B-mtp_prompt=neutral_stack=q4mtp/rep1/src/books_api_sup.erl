-module(books_api_sup).

-behaviour(supervisor).

-export([start_link/1, init/1]).

start_link(Port) ->
    supervisor:start_link({local, books_api_sup}, ?MODULE, [Port]).

init([Port]) ->
    %% NOTE: '_' must be the ATOM (a "_" string is compiled as a literal
    %% hostname rule and every request then fails with a bare 400), and the
    %% catch-all route needs bracket syntax "/[...]" (a bare "/..." would
    %% only match the literal path "/...").
    Dispatch = cowboy_router:compile([
        {'_', [{"/[...]", books_handler, []}]}
    ]),
    Listener = #{
        id => books_listener,
        start => {cowboy, start_clear,
                  [books_listener, [{port, Port}],
                   #{env => #{dispatch => Dispatch}}]}
    },
    {ok, {#{strategy => one_for_all, intensity => 100, period => 60}, [Listener]}}.