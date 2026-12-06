%%%-------------------------------------------------------------------
%% @doc book_api top level supervisor.
%% @end
%%%-------------------------------------------------------------------
-module(book_api_sup).

-behaviour(supervisor).

-export([start_link/0]).
-export([init/1]).

-define(SERVER, ?MODULE).

start_link() ->
    supervisor:start_link({local, ?SERVER}, ?MODULE, []).

init([]) ->
    SupFlags = #{
        strategy => one_for_one,
        intensity => 5,
        period => 10
    },
    Port = application:get_env(book_api, port, 8080),
    Dispatch = cowboy_router:compile([
        {'_', [
            {"/health", book_http, []},
            {"/books", book_http, []},
            {"/books/:id", book_http, []}
        ]}
    ]),
    ChildSpecs = [
        #{
            id => book_api_ranch,
            start => {ranch, start_listener, [
                book_api_ranch,
                ranch_tcp,
                #{
                    num_acceptors => 10,
                    port => Port,
                    max_connections => 1024
                },
                cowboy_clear,
                #{
                    dispatch => Dispatch
                }
            ]},
            restart => permanent,
            shutdown => infinity,
            type => worker,
            modules => [ranch, cowboy_clear]
        }
    ],
    {ok, {SupFlags, ChildSpecs}}.

%% internal functions
