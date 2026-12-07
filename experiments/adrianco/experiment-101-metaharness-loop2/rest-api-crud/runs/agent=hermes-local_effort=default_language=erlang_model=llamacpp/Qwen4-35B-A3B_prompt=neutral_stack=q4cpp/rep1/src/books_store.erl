-module(books_store).

-export([
    init_storage/1,
    init_counter/0,
    create_book/1,
    get_book/1,
    all_books/0,
    books_by_author/1,
    update_book/2,
    delete_book/1
]).

-record(book, {
    id,
    title,
    author,
    year,
    isbn
}).

-define(TABLE, books_table).
-define(COUNTER, books_counter).
-define(COUNTER_KEY, next_book_id).

%% -- storage bootstrap ------------------------------------------------------

%% @doc Brings up the embedded database (Mnesia, Erlang's embedded DB) with
%% the required bootstrap order: set the directory, create the schema, start
%% the application, create the table. Idempotent: safe to call on an
%% existing storage directory (data persists across restarts).
-spec init_storage(file:filename_all()) -> ok | {error, term()}.
init_storage(StorageDir) ->
    %% Best effort: Mnesia creates the directory itself when possible.
    _ = file:make_dir(StorageDir),
    ok = application:set_env(mnesia, dir, StorageDir),
    with_ok(ensure_schema(), fun() ->
        with_ok(ensure_mnesia_started(), fun() ->
            with_ok(ensure_table(), fun() ->
                %% disc_copies tables load from disk asynchronously after
                %% mnesia:start(); without this wait the table can briefly
                %% appear empty (which would reset the ID counter and cause
                %% ID collisions / data loss on restart).
                case mnesia:wait_for_tables([?TABLE], 10000) of
                    ok -> ok;
                    {error, Tables} -> {error, {tables_not_available, Tables}}
                end
            end)
        end)
    end).

with_ok(ok, Fun) -> Fun();
with_ok({error, _} = Error, _Fun) -> Error.

ensure_schema() ->
    case mnesia:create_schema([node()]) of
        ok -> ok;
        %% Schema already present (restart against an existing data dir).
        {error, {_, {already_exists, _}}} -> ok;
        {error, [{_, {already_exists, _}}]} -> ok;
        {error, Reason} -> {error, {schema_create_failed, Reason}}
    end.

ensure_mnesia_started() ->
    case application:ensure_all_started(mnesia) of
        {ok, _Apps} -> ok;
        {error, Reason} -> {error, {mnesia_start_failed, Reason}}
    end.

ensure_table() ->
    %% The record name MUST match the table's record_name option, otherwise
    %% writes abort with {no_exists, RecName}.
    case
        mnesia:create_table(?TABLE, [
            {attributes, record_info(fields, book)},
            {record_name, book},
            {type, set},
            {disc_copies, [node()]}
        ])
    of
        {atomic, ok} -> ok;
        {aborted, {already_exists, ?TABLE}} -> ok;
        {aborted, Reason} -> {error, {table_create_failed, Reason}}
    end.

%% @doc (Re)creates the dense-ID counter as a public ETS table owned by the
%% calling process (the long-lived listener worker) and re-syncs it from the
%% maximum existing ID, so IDs stay dense across restarts.
%% Returns ok | {error, Reason}: a failed re-sync must NOT silently fall
%% back to 0, because that would hand out IDs that collide with (and
%% overwrite) existing books.
-spec init_counter() -> ok | {error, term()}.
init_counter() ->
    case ets:info(?COUNTER) of
        undefined ->
            _ = ets:new(?COUNTER, [
                named_table,
                public,
                set,
                {read_concurrency, true},
                {write_concurrency, true}
            ]),
            ok;
        _Existing ->
            ok
    end,
    case mnesia:transaction(fun() -> mnesia:all_keys(?TABLE) end) of
        {atomic, Keys} when is_list(Keys) ->
            MaxId = case Keys of
                [] -> 0;
                _ -> lists:max(Keys)
            end,
            true = ets:insert(?COUNTER, {?COUNTER_KEY, MaxId}),
            ok;
        {aborted, Reason} ->
            {error, {counter_resync_failed, Reason}}
    end.

%% -- CRUD -------------------------------------------------------------------

%% @doc Creates a book. `Book' is a map with atom keys: `title' and `author'
%% (required, trimmed binaries), `year' (integer() | undefined) and `isbn'
%% (binary() | undefined). Returns {ok, Id, BookMap} | {error, Reason}.
-spec create_book(map()) -> {ok, integer(), map()} | {error, term()}.
create_book(#{title := Title, author := Author} = Book) ->
    Id = next_id(),
    Rec = #book{
        id = Id,
        title = Title,
        author = Author,
        year = maps:get(year, Book, undefined),
        isbn = maps:get(isbn, Book, undefined)
    },
    case mnesia:transaction(fun() -> mnesia:write(?TABLE, Rec, write) end) of
        {atomic, ok} -> {ok, Id, book_to_map(Rec)};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Returns {ok, BookMap} | error.
-spec get_book(integer()) -> {ok, map()} | error.
get_book(Id) ->
    case mnesia:dirty_read(?TABLE, Id) of
        [#book{} = Rec] -> {ok, book_to_map(Rec)};
        [] -> error
    end.

%% @doc All books, ordered by ID.
-spec all_books() -> [map()].
all_books() ->
    %% mnesia:foldl requires a transaction context (unlike dirty_read).
    case
        mnesia:transaction(fun() ->
            mnesia:foldl(fun(Rec, Acc) -> [book_to_map(Rec) | Acc] end, [], ?TABLE)
        end)
    of
        {atomic, Books} ->
            lists:sort(fun(A, B) -> maps:get(id, A) < maps:get(id, B) end, Books);
        {aborted, Reason} ->
            erlang:error({mnesia_read_failed, Reason})
    end.

%% @doc Books whose author contains `Author' as a case-insensitive substring.
-spec books_by_author(binary()) -> [map()].
books_by_author(Author) ->
    Needle = ascii_lower(Author),
    [
        Book
        || Book = #{author := BookAuthor} <- all_books(),
           binary:match(ascii_lower(BookAuthor), Needle) =/= nomatch
    ].

%% @doc Merges `Fields' (only the keys present) into the book with `Id'.
%% Returns {ok, BookMap} | {error, not_found} | {error, Reason}.
-spec update_book(integer(), map()) -> {ok, map()} | {error, term()}.
update_book(Id, Fields) ->
    Fun = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                {error, not_found};
            [#book{} = Rec] ->
                Rec2 = Rec#book{
                    title = maps:get(title, Fields, Rec#book.title),
                    author = maps:get(author, Fields, Rec#book.author),
                    year = maps:get(year, Fields, Rec#book.year),
                    isbn = maps:get(isbn, Fields, Rec#book.isbn)
                },
                ok = mnesia:write(?TABLE, Rec2, write),
                {ok, book_to_map(Rec2)}
        end
    end,
    flatten_transaction(Fun).

%% @doc Deletes the book with `Id'.
%% Returns ok | {error, not_found} | {error, Reason}.
-spec delete_book(integer()) -> ok | {error, term()}.
delete_book(Id) ->
    Fun = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                {error, not_found};
            [#book{}] ->
                ok = mnesia:delete(?TABLE, Id, write),
                ok
        end
    end,
    flatten_transaction(Fun).

%% -- internals --------------------------------------------------------------

next_id() ->
    ets:update_counter(?COUNTER, ?COUNTER_KEY, 1).

flatten_transaction(Fun) ->
    case mnesia:transaction(Fun) of
        {atomic, {ok, Result}} -> {ok, Result};
        {atomic, ok} -> ok;
        {atomic, {error, not_found}} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end.

book_to_map(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    #{
        id => Id,
        title => Title,
        author => Author,
        year => Year,
        isbn => Isbn
    }.

%% ASCII-only lowercasing on binaries. string:lowercase/1 must not be used on
%% binaries because it corrupts non-ASCII (UTF-8) bytes.
ascii_lower(Bin) when is_binary(Bin) ->
    list_to_binary([ascii_lower_byte(C) || <<C>> <= Bin]).

ascii_lower_byte(C) when C >= $A, C =< $Z -> C + 32;
ascii_lower_byte(C) -> C.