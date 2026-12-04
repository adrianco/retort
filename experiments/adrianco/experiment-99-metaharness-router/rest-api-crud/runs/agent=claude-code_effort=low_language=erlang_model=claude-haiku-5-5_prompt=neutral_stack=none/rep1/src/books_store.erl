%% Persistent book storage backed by an OTP dets table.
%% All access is serialised through this gen_server, which also owns the
%% auto-increment id counter.
-module(books_store).
-behaviour(gen_server).

-export([start_link/0, start_link/1]).
-export([create/1, fetch/1, list/1, update/2, delete/1]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2, terminate/2]).

-define(TAB, books_dets).
-define(COUNTER, '$next_id').

start_link() ->
    start_link(application:get_env(books_api, db_file, "books.dets")).

start_link(File) ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, File, []).

%% Attrs is a map with title, author, year, isbn (validated by books_validate).
create(Attrs) -> gen_server:call(?MODULE, {create, Attrs}).
fetch(Id) -> gen_server:call(?MODULE, {fetch, Id}).
%% Author filter is a case-insensitive exact match; undefined or <<>> means no filter.
list(Author) -> gen_server:call(?MODULE, {list, Author}).
update(Id, Attrs) -> gen_server:call(?MODULE, {update, Id, Attrs}).
delete(Id) -> gen_server:call(?MODULE, {delete, Id}).

init(File) ->
    case dets:open_file(?TAB, [{file, File}, {type, set}]) of
        {ok, Tab} -> {ok, Tab};
        {error, Reason} -> {stop, Reason}
    end.

handle_call({create, Attrs}, _From, Tab) ->
    Id = next_id(Tab),
    Book = Attrs#{id => Id},
    ok = dets:insert(Tab, [{Id, Book}, {?COUNTER, Id + 1}]),
    {reply, {ok, Book}, Tab};
handle_call({fetch, Id}, _From, Tab) ->
    Reply = case dets:lookup(Tab, Id) of
        [{_, Book}] -> {ok, Book};
        [] -> not_found
    end,
    {reply, Reply, Tab};
handle_call({list, Author}, _From, Tab) ->
    All = dets:foldl(fun({K, B}, Acc) when is_integer(K) -> [B | Acc];
                        (_, Acc) -> Acc
                     end, [], Tab),
    Matching = [B || B <- All, matches_author(B, Author)],
    Sorted = lists:sort(fun(#{id := A}, #{id := B}) -> A =< B end, Matching),
    {reply, Sorted, Tab};
handle_call({update, Id, Attrs}, _From, Tab) ->
    case dets:member(Tab, Id) of
        true ->
            Book = Attrs#{id => Id},
            ok = dets:insert(Tab, {Id, Book}),
            {reply, {ok, Book}, Tab};
        false ->
            {reply, not_found, Tab}
    end;
handle_call({delete, Id}, _From, Tab) ->
    case dets:member(Tab, Id) of
        true ->
            ok = dets:delete(Tab, Id),
            {reply, ok, Tab};
        false ->
            {reply, not_found, Tab}
    end;
handle_call(_Unknown, _From, Tab) ->
    {reply, {error, unknown_call}, Tab}.

handle_cast(_Msg, Tab) ->
    {noreply, Tab}.

handle_info(_Msg, Tab) ->
    {noreply, Tab}.

terminate(_Reason, Tab) ->
    dets:close(Tab),
    ok.

%% Internal

next_id(Tab) ->
    case dets:lookup(Tab, ?COUNTER) of
        [{_, Next}] -> Next;
        [] -> 1
    end.

matches_author(_Book, undefined) -> true;
matches_author(_Book, <<>>) -> true;
matches_author(#{author := Author}, Filter) ->
    norm(Author) =:= norm(Filter).

norm(Bin) ->
    unicode:characters_to_binary(string:lowercase(Bin)).
