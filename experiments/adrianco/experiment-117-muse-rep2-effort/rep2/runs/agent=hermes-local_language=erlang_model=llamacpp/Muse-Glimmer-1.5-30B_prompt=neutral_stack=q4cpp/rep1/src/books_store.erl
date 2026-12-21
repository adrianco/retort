-module(books_store).
-compile({no_auto_import, [get/1]}).
-behaviour(gen_server).

-export([start_link/0, init_db/1, create/1, get/1, list/1, update/2, delete/1, clear/0]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2, terminate/2, code_change/3]).

-record(book, {id, title, author, year = undefined, isbn = undefined}).

%% Pure validation, exported for unit tests.
-export([validate/1]).

-record(state, {}).

start_link() -> gen_server:start_link({local, ?MODULE}, ?MODULE, [], []).

%% Bootstrap Mnesia. Must run before the HTTP listener starts.
init_db(Dir) ->
    ok = application:set_env(mnesia, dir, Dir),
    _ = mnesia:create_schema([node()]),
    {ok, _} = application:ensure_all_started(mnesia),
    case mnesia:create_table(book,
                             [{disc_copies, [node()]},
                              {record_name, book},
                              {type, set},
                              {attributes, record_info(fields, book)}]) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, book}} -> ok
    end,
    ok = mnesia:wait_for_tables([book], 5000),
    ensure_counter(),
    ok.

ensure_counter() ->
    case ets:info(books_id_counter) of
        undefined ->
            T = ets:new(books_id_counter, [named_table, public, set]),
            Max = case mnesia:dirty_all_keys(book) of
                      [] -> 0;
                      Keys -> lists:max(Keys)
                  end,
            ets:insert(T, {next_id, Max});
        _ -> ok
    end.

next_id() ->
    ensure_counter(),
    ets:update_counter(books_id_counter, next_id, 1).

create(Attrs) ->
    case validate(Attrs) of
        {error, _} = Err -> Err;
        ok ->
            Book = #book{id = next_id(),
                         title = maps:get(title, Attrs),
                         author = maps:get(author, Attrs),
                         year = maps:get(year, Attrs, undefined),
                         isbn = maps:get(isbn, Attrs, undefined)},
            {atomic, ok} = mnesia:transaction(fun() -> mnesia:write(Book) end),
            {ok, book_to_map(Book)}
    end.

get(Id) ->
    case mnesia:dirty_read(book, Id) of
        [#book{} = Book] -> {ok, book_to_map(Book)};
        [] -> {error, not_found}
    end.

list(undefined) ->
    list_all();
list(Filter) when is_binary(Filter) ->
    [B || B <- list_all(), author_matches(maps:get(<<"author">>, B), Filter)].

list_all() ->
    {atomic, Books} = mnesia:transaction(fun() -> mnesia:foldl(fun(R, Acc) -> [R | Acc] end, [], book) end),
    [book_to_map(B) || B <- lists:sort(fun(#book{id = A}, #book{id = B}) -> A =< B end, Books)].

update(Id, Attrs) ->
    case get(Id) of
        {error, not_found} -> {error, not_found};
        {ok, Existing} ->
            Merged = maps:merge(to_atom_map(Existing), Attrs),
            case validate(Merged) of
                {error, _} = Err -> Err;
                ok ->
                    Book = #book{id = Id,
                                 title = maps:get(title, Merged),
                                 author = maps:get(author, Merged),
                                 year = maps:get(year, Merged, undefined),
                                 isbn = maps:get(isbn, Merged, undefined)},
                    {atomic, ok} = mnesia:transaction(fun() -> mnesia:write(Book) end),
                    {ok, book_to_map(Book)}
            end
    end.

delete(Id) ->
    case get(Id) of
        {error, not_found} -> {error, not_found};
        {ok, _} ->
            {atomic, ok} = mnesia:transaction(fun() -> mnesia:delete({book, Id}) end),
            ok
    end.

clear() ->
    _ = mnesia:clear_table(book),
    case ets:info(books_id_counter) of
        undefined -> ok;
        _ -> ets:insert(books_id_counter, {next_id, 0})
    end.

%% Validate a map with atom keys. title/author required, non-empty strings.
validate(Attrs) ->
    case required(Attrs, title) of
        ok ->
            case required(Attrs, author) of
                ok -> optional_fields(Attrs);
                Err -> Err
            end;
        Err -> Err
    end.

required(Attrs, Key) ->
    case maps:get(Key, Attrs, undefined) of
        V when is_binary(V) ->
            case trim(V) of
                <<>> -> {error, list_to_binary(atom_to_list(Key) ++ " must not be empty")};
                _ -> ok
            end;
        _ -> {error, list_to_binary(atom_to_list(Key) ++ " is required and must be a non-empty string")}
    end.

optional_fields(Attrs) ->
    case maps:get(year, Attrs, undefined) of
        undefined -> check_isbn(Attrs);
        Y when is_integer(Y) -> check_isbn(Attrs);
        _ -> {error, <<"year must be an integer">>}
    end.

check_isbn(Attrs) ->
    case maps:get(isbn, Attrs, undefined) of
        undefined -> ok;
        V when is_binary(V) -> ok;
        _ -> {error, <<"isbn must be a string">>}
    end.

trim(B) -> list_to_binary(string:trim(binary_to_list(B))).

author_matches(Author, Filter) ->
    Fold = fun(C) -> if C >= $A, C =< $Z -> C + 32; true -> C end end,
    string:str([Fold(C) || C <- binary_to_list(Author)],
               [Fold(C) || C <- binary_to_list(Filter)]) =/= 0.

book_to_map(#book{id = Id, title = T, author = A, year = Y, isbn = I}) ->
    #{<<"id">> => Id,
      <<"title">> => T,
      <<"author">> => A,
      <<"year">> => maybe_null(Y),
      <<"isbn">> => maybe_null(I)}.

maybe_null(undefined) -> null;
maybe_null(V) -> V.

to_atom_map(M) ->
    maps:from_list([{list_to_atom(binary_to_list(K)),
                     case V of null -> undefined; _ -> V end}
                    || {K, V} <- maps:to_list(M)]).

%% gen_server callbacks (unused apart from start_link; storage is Mnesia).
init([]) -> {ok, #state{}}.
handle_call(_Req, _From, State) -> {reply, {error, unsupported}, State}.
handle_cast(_Msg, State) -> {noreply, State}.
handle_info(_Msg, State) -> {noreply, State}.
terminate(_Reason, _State) -> ok.
code_change(_Old, State, _Extra) -> {ok, State}.
