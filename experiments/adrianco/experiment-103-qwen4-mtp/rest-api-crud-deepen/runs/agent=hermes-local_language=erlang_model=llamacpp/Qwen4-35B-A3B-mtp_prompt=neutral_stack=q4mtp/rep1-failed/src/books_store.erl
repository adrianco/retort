%% @doc Mnesia-backed storage for the book collection.
%%
%% Mnesia is Erlang's built-in distributed embedded database, so it satisfies
%% the "SQLite or language-equivalent embedded DB" requirement with zero extra
%% dependencies. This module owns a small ETS counter (via a gen_server) that
%% hands out dense, collision-free integer ids, and exposes CRUD helpers that
%% run as mnesia transactions.
-module(books_store).

-behaviour(gen_server).

%% Public API
-export([
    start_link/0,
    create/1,
    get/1,
    all/0,
    filter_by_author/1,
    update/2,
    delete/1
]).

%% gen_server callbacks
-export([
    init/1,
    handle_call/3,
    handle_cast/2,
    handle_info/2,
    terminate/2,
    code_change/3
]).

-include("books.hrl").

-define(TABLE, book).
-define(COUNTER, book_id_counter).

%% ------------------------------------------------------------------
%% gen_server
%% ------------------------------------------------------------------

start_link() ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, [], []).

init([]) ->
    _Tid = ets:new(?COUNTER, [named_table, public, set]),
    Max = max_existing_id(),
    true = ets:insert(?COUNTER, {next_id, Max}),
    {ok, #{}}.

handle_call(allocate_id, _From, State) ->
    Id = ets:update_counter(?COUNTER, next_id, 1),
    {reply, Id, State};
handle_call(_Msg, _From, State) ->
    {reply, {error, unknown_call}, State}.

handle_cast(_Msg, State) -> {noreply, State}.
handle_info(_Msg, State) -> {noreply, State}.
terminate(_Reason, _State) -> ok.
code_change(_OldVsn, State, _Extra) -> {ok, State}.

%% Largest id currently persisted, so a restart never reuses an id.
max_existing_id() ->
    F = fun() ->
        mnesia:foldl(fun(#book{id = Id}, Acc) -> erlang:max(Acc, Id) end, 0, ?TABLE)
    end,
    case mnesia:transaction(F) of
        {atomic, Max} -> Max;
        {aborted, _Reason} -> 0
    end.

allocate_id() ->
    gen_server:call(?MODULE, allocate_id).

%% ------------------------------------------------------------------
%% CRUD
%% ------------------------------------------------------------------

%% @doc Create a book from validated params; assigns the next id.
-spec create(map()) -> {ok, #book{}} | {error, term()}.
create(#{title := Title, author := Author} = Book) ->
    Id = allocate_id(),
    Rec = #book{
        id = Id,
        title = Title,
        author = Author,
        year = maps:get(year, Book, undefined),
        isbn = maps:get(isbn, Book, undefined)
    },
    F = fun() -> mnesia:write(Rec) end,
    case mnesia:transaction(F) of
        {atomic, ok} -> {ok, Rec};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Fetch one book by id.
-spec get(integer()) -> {ok, #book{}} | {error, not_found | term()}.
get(Id) ->
    F = fun() -> mnesia:read(?TABLE, Id) end,
    case mnesia:transaction(F) of
        {atomic, [#book{} = Rec]} -> {ok, Rec};
        {atomic, []} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc All books.
-spec all() -> {ok, [#book{}]} | {error, term()}.
all() ->
    F = fun() ->
        mnesia:foldl(fun(Rec, Acc) -> [Rec | Acc] end, [], ?TABLE)
    end,
    case mnesia:transaction(F) of
        {atomic, Recs} -> {ok, Recs};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Books whose author contains Filter (case-insensitive substring match).
-spec filter_by_author(binary()) -> {ok, [#book{}]} | {error, term()}.
filter_by_author(Filter) ->
    case all() of
        {ok, Recs} ->
            LowerFilter = to_lower_ascii(Filter),
            Matched = [Rec || #book{author = A} = Rec <- Recs, author_matches(A, LowerFilter)],
            {ok, Matched};
        {error, Reason} -> {error, Reason}
    end.

%% @doc Replace the mutable fields of an existing book (full update).
-spec update(integer(), map()) -> {ok, #book{}} | {error, not_found | term()}.
update(Id, #{title := Title, author := Author} = Book) ->
    Year = maps:get(year, Book, undefined),
    Isbn = maps:get(isbn, Book, undefined),
    F = fun() ->
        case mnesia:read(?TABLE, Id) of
            [] ->
                not_found;
            [_Existing] ->
                Rec = #book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn},
                ok = mnesia:write(Rec),
                {ok, Rec}
        end
    end,
    case mnesia:transaction(F) of
        {atomic, {ok, Rec}} -> {ok, Rec};
        {atomic, not_found} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Delete a book by id.
-spec delete(integer()) -> ok | {error, not_found | term()}.
delete(Id) ->
    F = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] -> not_found;
            [_] ->
                %% Use the {Table, Key} form: mnesia:delete/1 with a bare
                %% record aborts with {bad_type, ...} on this OTP/mnesia.
                mnesia:delete({?TABLE, Id}),
                ok
        end
    end,
    case mnesia:transaction(F) of
        {atomic, ok} -> ok;
        {atomic, not_found} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end.

%% ------------------------------------------------------------------
%% Internal
%% ------------------------------------------------------------------

author_matches(AuthorBin, LowerFilter) when is_binary(AuthorBin) ->
    binary:match(to_lower_ascii(AuthorBin), LowerFilter) =/= nomatch;
author_matches(_, _) ->
    false.

%% ASCII-only downcasing (UTF-8 safe: only touches bytes $A-$Z).
to_lower_ascii(B) when is_binary(B) ->
    list_to_binary([down(C) || C <- binary_to_list(B)]).

down(C) when C >= $A, C =< $Z -> C + 32;
down(C) -> C.