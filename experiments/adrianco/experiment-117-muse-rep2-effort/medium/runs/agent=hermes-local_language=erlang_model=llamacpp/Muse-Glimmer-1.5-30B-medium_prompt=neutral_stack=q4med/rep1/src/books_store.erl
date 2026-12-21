-module(books_store).
-behaviour(gen_server).

-export([start_link/0, create/1, get/1, list_all/0, list_by_author/1, update/2, delete/1]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2, terminate/2, code_change/3]).

%% Mnesia-backed storage. All data access is serialised through this
%% gen_server, which also owns the ETS auto-increment id counter.

-record(book, {id :: pos_integer(), title :: binary(), author :: binary(),
               year :: integer() | undefined, isbn :: binary() | undefined}).

-define(TABLE, book).
-define(COUNTER, books_id_counter).

start_link() -> gen_server:start_link({local, ?MODULE}, ?MODULE, [], []).

create(Params) -> gen_server:call(?MODULE, {create, Params}).
get(Id) -> gen_server:call(?MODULE, {get, Id}).
list_all() -> gen_server:call(?MODULE, list_all).
list_by_author(Filter) -> gen_server:call(?MODULE, {list_by_author, Filter}).
update(Id, Params) -> gen_server:call(?MODULE, {update, Id, Params}).
delete(Id) -> gen_server:call(?MODULE, {delete, Id}).

init([]) ->
    ok = setup_mnesia(),
    ok = init_counter(),
    {ok, #{}}.

%% ------------------------------------------------------------------
%% Storage setup
%% ------------------------------------------------------------------

setup_mnesia() ->
    Dir = application:get_env(books, dir, "data"),
    ok = filelib:ensure_dir(filename:join(Dir, "placeholder")),
    application:set_env(mnesia, dir, Dir),
    _ = application:load(mnesia),
    _ = case mnesia:create_schema([node()]) of
            ok -> ok;
            {error, {_, {already_exists, _}}} -> ok;
            Other -> Other
        end,
    _ = mnesia:start(),
    case mnesia:create_table(?TABLE, [{disc_copies, [node()]},
                                      {record_name, ?TABLE},
                                      {attributes, record_info(fields, ?TABLE)},
                                      {type, set}]) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, ?TABLE}} -> ok;
        TableResult -> exit({create_table_failed, TableResult})
    end,
    ok = mnesia:wait_for_tables([?TABLE], 5000),
    ok.

init_counter() ->
    case ets:info(?COUNTER) of
        undefined ->
            ets:new(?COUNTER, [named_table, public, set]),
            ets:insert(?COUNTER, {next_id, 0});
        _ -> ok
    end,
    Max = mnesia:transaction(fun() -> lists:max([0 | mnesia:all_keys(?TABLE)]) end),
    Current = ets:lookup_element(?COUNTER, next_id, 2),
    case Max of
        {atomic, MaxId} when MaxId >= Current ->
            ets:insert(?COUNTER, {next_id, MaxId});
        _ -> ok
    end,
    ok.

%% ------------------------------------------------------------------
%% API handlers
%% ------------------------------------------------------------------

handle_call({create, Params}, _From, State) ->
    Id = ets:update_counter(?COUNTER, next_id, 1),
    Rec = make_record(Id, Params),
    case mnesia:transaction(fun() -> mnesia:write(Rec) end) of
        {atomic, ok} -> {reply, {ok, to_map(Rec)}, State};
        {aborted, Reason} -> {reply, {error, Reason}, State}
    end;
handle_call({get, Id}, _From, State) ->
    Reply = mnesia:transaction(fun() ->
        case mnesia:read(?TABLE, Id) of
            [Rec] -> {ok, to_map(Rec)};
            [] -> not_found
        end
    end),
    {reply, unwrap(Reply), State};
handle_call(list_all, _From, State) ->
    Reply = mnesia:transaction(fun() ->
        [to_map(R) || R <- mnesia:foldl(fun(Rec, Acc) -> [Rec | Acc] end, [], ?TABLE)]
    end),
    {reply, sort_books(unwrap(Reply)), State};
handle_call({list_by_author, Filter}, _From, State) ->
    All = case mnesia:transaction(fun() ->
        [to_map(R) || R <- mnesia:foldl(fun(Rec, Acc) -> [Rec | Acc] end, [], ?TABLE)]
    end) of
        {atomic, Books} -> Books;
        {aborted, _} -> []
    end,
    {reply, sort_books([B || B <- All, author_matches(B, Filter)]), State};
handle_call({update, Id, Params}, _From, State) ->
    Reply = mnesia:transaction(fun() ->
        case mnesia:read(?TABLE, Id) of
            [] -> not_found;
            _ ->
                Rec = make_record(Id, Params),
                mnesia:write(Rec),
                {ok, to_map(Rec)}
        end
    end),
    {reply, unwrap(Reply), State};
handle_call({delete, Id}, _From, State) ->
    Reply = mnesia:transaction(fun() ->
        case mnesia:read(?TABLE, Id) of
            [] -> not_found;
            [Rec] -> mnesia:delete(?TABLE, Rec#book.id, write), {ok, deleted}
        end
    end),
    {reply, unwrap(Reply), State}.

handle_cast(_Msg, State) -> {noreply, State}.
handle_info(_Info, State) -> {noreply, State}.
terminate(_Reason, _State) -> ok.
code_change(_OldVsn, State, _Extra) -> {ok, State}.

%% ------------------------------------------------------------------
%% Helpers
%% ------------------------------------------------------------------

make_record(Id, Params) ->
    #book{id = Id,
          title = maps:get(title, Params),
          author = maps:get(author, Params),
          year = maps:get(year, Params, undefined),
          isbn = maps:get(isbn, Params, undefined)}.

to_map(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    M = #{<<"id">> => Id, <<"title">> => Title, <<"author">> => Author},
    M1 = case Year of undefined -> M; _ -> M#{<<"year">> => Year} end,
    case Isbn of undefined -> M1; _ -> M1#{<<"isbn">> => Isbn} end.

unwrap({atomic, V}) -> V;
unwrap({aborted, Reason}) -> {error, Reason}.

sort_books(Books) -> lists:sort(fun(A, B) -> maps:get(<<"id">>, A) =< maps:get(<<"id">>, B) end, Books).

author_matches(#{<<"author">> := Author}, Filter) ->
    binary:match(lower_bin(Author), lower_bin(Filter)) =/= nomatch.

lower_bin(Bin) ->
    list_to_binary([lower_char(C) || C <- binary_to_list(Bin)]).

lower_char(C) when C >= $A, C =< $Z -> C + 32;
lower_char(C) -> C.
