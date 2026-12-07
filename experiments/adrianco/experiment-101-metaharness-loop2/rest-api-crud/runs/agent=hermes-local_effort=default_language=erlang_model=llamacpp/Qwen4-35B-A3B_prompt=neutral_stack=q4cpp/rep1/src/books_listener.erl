-module(books_listener).

-behaviour(gen_server).

-export([start_link/1, stop/0, port/0]).

-export([
    init/1,
    handle_call/3,
    handle_cast/2,
    handle_info/2,
    terminate/2,
    code_change/3
]).

%% The ranch listener reference. Any term is a valid ranch ref; it is used
%% by ranch:get_port/1 (to discover the real bound port) and by
%% cowboy:stop_listener/1.
-define(REF, books_http_listener).

%% -- public API -------------------------------------------------------------

start_link(Port) ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, [Port], []).

stop() ->
    gen_server:stop(?MODULE).

%% @doc The actually bound port. Differs from the configured port when the
%% configured port is 0 (OS-assigned ephemeral port).
port() ->
    gen_server:call(?MODULE, port).

%% -- gen_server callbacks ---------------------------------------------------

init([Port]) ->
    %% The dense-ID counter is an ETS table owned by this (long-lived)
    %% process; it is (re)created and re-synced from Mnesia on every start.
    case books_store:init_counter() of
        ok ->
            start_cowboy(Port);
        {error, Reason} ->
            {stop, Reason}
    end.

start_cowboy(Port) ->
    Dispatch = cowboy_router:compile([
        {'_', [
            {"/health", health_handler, []},
            {"/books", books_collection_handler, []},
            {"/books/:id", books_item_handler, []}
        ]}
    ]),
    case cowboy:start_clear(?REF, [{port, Port}], #{env => #{dispatch => Dispatch}}) of
        {ok, Pid} ->
            MonRef = erlang:monitor(process, Pid),
            {ok, #{pid => Pid, mon => MonRef}};
        {error, Reason} ->
            {stop, {failed_to_start_listener, Reason}}
    end.

handle_call(port, _From, State) ->
    {reply, ranch:get_port(?REF), State};
handle_call(_Request, _From, State) ->
    {reply, {error, bad_call}, State}.

handle_cast(_Msg, State) ->
    {noreply, State}.

handle_info({'DOWN', MonRef, process, Pid, Reason}, #{pid := Pid, mon := MonRef} = State) ->
    %% The HTTP listener died: take the whole worker down so the supervisor
    %% restarts it (fresh cowboy listener, re-synced ID counter).
    {stop, {cowboy_listener_died, Reason}, State};
handle_info(_Info, State) ->
    {noreply, State}.

terminate(_Reason, _State) ->
    %% Best effort: a no-op if the cowboy listener already died.
    try cowboy:stop_listener(?REF) catch _:_ -> ok end,
    ok.

code_change(_OldVsn, State, _Extra) ->
    {ok, State}.