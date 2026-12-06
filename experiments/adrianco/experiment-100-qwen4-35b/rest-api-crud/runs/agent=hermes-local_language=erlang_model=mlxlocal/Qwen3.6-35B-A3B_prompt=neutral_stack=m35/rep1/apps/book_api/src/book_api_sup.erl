%%%-------------------------------------------------------------------
%% @doc book_api top level supervisor.
%% @end
%%%-------------------------------------------------------------------
-module(book_api_sup).

-behaviour(supervisor).

-export([start_link/0]).
-export([init/1]).

start_link() ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, []).

init([]) ->
    SupFlags = #{
        strategy => one_for_one,
        intensity => 5,
        period => 10
    },
    %% Initialize the database
    ok = book_db:init(),
    Port = application:get_env(book_api, port, 8080),
    %% Start the HTTP server
    {ok, _Pid} = book_server:start_link(Port),
    ChildSpecs = [],
    {ok, {SupFlags, ChildSpecs}}.
