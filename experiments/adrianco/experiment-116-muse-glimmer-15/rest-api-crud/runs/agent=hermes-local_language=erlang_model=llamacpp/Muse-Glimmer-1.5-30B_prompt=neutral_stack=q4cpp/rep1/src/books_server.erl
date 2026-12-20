-module(books_server).
-behaviour(gen_server).

-export([start_link/0, init/1, handle_call/3, handle_cast/2, handle_info/2,
         terminate/2, code_change/3]).

-define(LISTENER, books_listener).

start_link() ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, [], []).

init([]) ->
    Port = application:get_env(books, port, 4000),
    Dir = application:get_env(books, mnesia_dir, "data/mnesia"),
    ok = books_store:init_storage(Dir),
    Dispatch = cowboy_router:compile(
                 [{'_', [{"/health", health_handler, #{}},
                         {"/books", books_handler, #{collection => true}},
                         {"/books/:id", books_handler, #{collection => false}}]}]),
    {ok, _Pid} = start_listener(Port, Dispatch),
    {ok, #{listener => ?LISTENER}}.

%% cowboy:start_clear can report already_started if a previous listener
%% is still shutting down; stop it and retry once.
start_listener(Port, Dispatch) ->
    case cowboy:start_clear(?LISTENER, [{port, Port}],
                            #{env => #{dispatch => Dispatch}}) of
        {ok, Pid} -> {ok, Pid};
        {error, {already_started, _Old}} ->
            _ = cowboy:stop_listener(?LISTENER),
            timer:sleep(100),
            cowboy:start_clear(?LISTENER, [{port, Port}],
                               #{env => #{dispatch => Dispatch}})
    end.

handle_call(_Msg, _From, State) ->
    {reply, ok, State}.

handle_cast(_Msg, State) ->
    {noreply, State}.

handle_info(_Info, State) ->
    {noreply, State}.

terminate(_Reason, _State) ->
    try cowboy:stop_listener(?LISTENER) catch _:_ -> ok end,
    try books_store:stop_storage() catch _:_ -> ok end,
    ok.

code_change(_OldVsn, State, _Extra) ->
    {ok, State}.
