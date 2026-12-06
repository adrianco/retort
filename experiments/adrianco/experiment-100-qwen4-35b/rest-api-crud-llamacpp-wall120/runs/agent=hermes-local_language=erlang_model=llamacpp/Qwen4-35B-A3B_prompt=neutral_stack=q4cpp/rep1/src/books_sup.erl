-module(books_sup).

%% Supervisor owning the Cowboy HTTP listener.

-behaviour(supervisor).

-export([start_link/0]).
-export([init/1]).

start_link() ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, []).

init([]) ->
    Port = application:get_env(books, port, 8080),
    Dispatch = cowboy_router:compile([
        {'_', [
            {"/health", books_handler, [health]},
            {"/books", books_handler, [collection]},
            {"/books/:id", books_handler, [item]}
        ]}
    ]),
    Http = #{
        id => http,
        start => {cowboy, start_clear, [
            books_http,
            %% NOTE: this ranch/cowboy version validates transport opts and
            %% rejects a top-level `port' key; the port must travel inside
            %% socket_opts, which the legacy list form does for us.
            [{port, Port}],
            #{env => #{dispatch => Dispatch}}
        ]},
        type => worker
    },
    {ok, {#{strategy => one_for_one, intensity => 10, period => 60}, [Http]}}.