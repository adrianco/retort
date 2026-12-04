-module(books_sup).
-behaviour(supervisor).

-export([start_link/0]).
-export([init/1]).

start_link() ->
    supervisor:start_link({local, ?MODULE}, ?MODULE, []).

init([]) ->
    Port = application:get_env(books_api, port, 8080),
    Flags = #{strategy => one_for_one, intensity => 5, period => 10},
    Children = [
        #{id => books_store, start => {books_store, start_link, []}},
        #{id => books_http, start => {books_http, start_link, [Port]}}
    ],
    {ok, {Flags, Children}}.
