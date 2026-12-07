-module(books_app).

-behaviour(application).

-export([start/2, stop/1]).

%% -- application behaviour -------------------------------------------------

start(_StartType, _StartArgs) ->
    Port = application:get_env(books, port, 8080),
    StorageDir = application:get_env(books, storage_dir, "data"),
    case books_store:init_storage(StorageDir) of
        ok ->
            case books_sup:start_link(Port) of
                {ok, SupPid} -> {ok, SupPid};
                {error, Reason} -> {error, Reason}
            end;
        {error, Reason} ->
            {error, Reason}
    end.

stop(_State) ->
    %% Stop the HTTP listener tree first (and wait for it) so that no
    %% request can hit Mnesia after it has been shut down, then stop Mnesia.
    stop_supervisor_tree(),
    try mnesia:stop() catch _:_ -> ok end,
    ok.

%% -- internals -------------------------------------------------------------

%% Unlink, then shut the supervisor down and wait until it is really gone.
%% The unlink matters: the supervisor was start_link()ed by this process,
%% so its exit signal would otherwise be delivered back to the application
%% master while it is still running stop/1.
stop_supervisor_tree() ->
    case whereis(books_sup) of
        undefined ->
            ok;
        SupPid when is_pid(SupPid) ->
            _ = unlink(SupPid),
            MonRef = erlang:monitor(process, SupPid),
            exit(SupPid, shutdown),
            receive
                {'DOWN', MonRef, process, SupPid, _Reason} -> ok
            after 10000 -> ok
            end,
            _ = erlang:demonitor(MonRef, [flush]),
            ok
    end.