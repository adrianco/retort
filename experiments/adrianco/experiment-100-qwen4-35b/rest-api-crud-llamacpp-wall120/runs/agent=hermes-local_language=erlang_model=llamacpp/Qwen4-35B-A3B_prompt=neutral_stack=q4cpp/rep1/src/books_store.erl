-module(books_store).

%% Storage for the book collection, backed by Mnesia — Erlang/OTP's
%% built-in embedded database (the language-equivalent of SQLite for
%% this task). Data is persisted with disc_copies under the configured
%% mnesia directory.
%%
%% All write operations run inside Mnesia transactions. Book IDs are
%% dense positive integers drawn from an atomic ETS counter that is
%% re-synchronised with the highest stored ID on every init/0.

-export([
    init/0,
    create/1,
    all/0,
    filter_by_author/1,
    get/1,
    update/2,
    delete/1,
    clear/0,
    to_map/1
]).

-record(books, {
    id :: integer(),
    title :: binary(),
    author :: binary(),
    year :: integer() | undefined,
    isbn :: binary() | undefined
}).

-define(TABLE, books).
-define(COUNTER, books_id_counter).
-define(COUNTER_KEY, next_id).
-define(WAIT_TIMEOUT, 15000).

-export_type([book/0]).
-type book() :: #books{}.

%% -- Bootstrap ----------------------------------------------------------------------------------------------------

%% Initialise storage: make sure the Mnesia schema and the books table
%% exist, start Mnesia if needed, and re-synchronise the ID counter.
%% Safe to call repeatedly (e.g. from tests): if Mnesia is already
%% running on this node, the existing instance is reused.
-spec init() -> ok | {error, term()}.
init() ->
    case bootstrap_mnesia() of
        ok ->
            case ensure_table() of
                ok ->
                    sync_counter();
                {error, Reason} ->
                    {error, Reason}
            end;
        {error, Reason} ->
            {error, Reason}
    end.

%% Make sure Mnesia is running on this node with the configured
%% directory and an existing schema.
bootstrap_mnesia() ->
    Dir = application:get_env(books, mnesia_dir, default_dir()),
    case is_mnesia_running() of
        true ->
            ok;
        false ->
            ok = application:set_env(mnesia, dir, Dir),
            case ensure_schema(Dir) of
                ok ->
                    case application:start(mnesia) of
                        ok ->
                            ok;
                        {error, {already_started, mnesia}} ->
                            ok;
                        {error, StartReason} ->
                            {error, {mnesia_start_failed, StartReason}}
                    end;
                {error, SchemaReason} ->
                    {error, SchemaReason}
            end
    end.

default_dir() ->
    filename:absname("books_data").

is_mnesia_running() ->
    lists:keyfind(mnesia, 1, application:which_applications()) =/= false.

ensure_schema(Dir) ->
    SchemaFile = filename:join(Dir, "schema.DAT"),
    case filelib:is_file(SchemaFile) of
        true ->
            ok;
        false ->
            ok = filelib:ensure_dir(filename:join(Dir, "placeholder")),
            case mnesia:create_schema([node()]) of
                ok ->
                    ok;
                {atomic, ok} ->
                    ok;
                {error, {_, {already_exists, _}}} ->
                    ok;
                {error, Reason} ->
                    {error, {schema_create_failed, Reason}}
            end
    end.

ensure_table() ->
    Created =
        case mnesia:create_table(?TABLE, [
            {record_name, books},
            {attributes, record_info(fields, books)},
            {type, set},
            {disc_copies, [node()]}
        ]) of
            {atomic, ok} ->
                ok;
            {aborted, {already_exists, ?TABLE}} ->
                ok;
            {aborted, Reason} ->
                {error, {table_create_failed, Reason}}
        end,
    case Created of
        ok ->
            wait_for_table();
        {error, _} = Error ->
            Error
    end.

wait_for_table() ->
    case mnesia:wait_for_tables([?TABLE], ?WAIT_TIMEOUT) of
        ok ->
            ok;
        Other ->
            {error, {wait_for_tables_failed, Other}}
    end.

%% -- ID counter -----------------------------------------------------------------------------------------------------

%% Reset the ETS counter to the highest ID currently stored, so IDs
%% stay dense and never collide after a restart.
sync_counter() ->
    case ets:info(?COUNTER, name) of
        undefined ->
            _ = ets:new(?COUNTER, [named_table, public, set]);
        _ ->
            ok
    end,
    true = ets:insert(?COUNTER, {?COUNTER_KEY, max_id()}),
    ok.

max_id() ->
    case mnesia:transaction(fun() -> mnesia:all_keys(?TABLE) end) of
        {atomic, Keys} when is_list(Keys) ->
            case Keys of
                [] ->
                    0;
                _ ->
                    lists:max(Keys)
            end;
        {aborted, _Reason} ->
            0
    end.

next_id() ->
    ets:update_counter(?COUNTER, ?COUNTER_KEY, 1).

%% -- CRUD -----------------------------------------------------------------------------------------------------------

%% Create a book from validated fields
%% (see books_validate:validate/1). Assigns the next ID.
-spec create(map()) -> {ok, book()} | {error, term()}.
create(#{title := Title, author := Author} = Fields) ->
    Book = #books{
        id = next_id(),
        title = Title,
        author = Author,
        year = maps:get(year, Fields, undefined),
        isbn = maps:get(isbn, Fields, undefined)
    },
    case mnesia:transaction(fun() -> mnesia:write(Book) end) of
        {atomic, ok} ->
            {ok, Book};
        {aborted, Reason} ->
            {error, Reason}
    end.

%% All books, ordered by ID.
-spec all() -> [book()].
all() ->
    F = fun() -> mnesia:match_object(#books{_ = '_'}) end,
    case mnesia:transaction(F) of
        {atomic, Books} ->
            lists:sort(fun(#books{id = A}, #books{id = B}) -> A < B end, Books);
        {aborted, _Reason} ->
            []
    end.

%% Books whose author contains the given filter string
%% (case-insensitive, ASCII case folding). An empty filter matches all.
-spec filter_by_author(binary()) -> [book()].
filter_by_author(Author) when is_binary(Author) ->
    Filter = to_lower_ascii(Author),
    case Filter of
        <<>> ->
            all();
        _ ->
            [
                Book
                || Book = #books{author = A} <- all(),
                    binary:match(to_lower_ascii(A), Filter) =/= nomatch
            ]
    end.

%% Fetch one book by ID.
-spec get(integer()) -> {ok, book()} | error.
get(Id) when is_integer(Id) ->
    case mnesia:dirty_read(?TABLE, Id) of
        [#books{} = Book] ->
            {ok, Book};
        [] ->
            error
    end.

%% Replace the mutable fields of a book with validated fields.
-spec update(integer(), map()) -> {ok, book()} | {error, not_found | term()}.
update(Id, #{title := _Title, author := _Author} = Fields) when is_integer(Id) ->
    F = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                mnesia:abort(not_found);
            [#books{} = Old] ->
                New = Old#books{
                    title = maps:get(title, Fields),
                    author = maps:get(author, Fields),
                    year = maps:get(year, Fields, undefined),
                    isbn = maps:get(isbn, Fields, undefined)
                },
                ok = mnesia:write(New),
                New
        end
    end,
    case mnesia:transaction(F) of
        {atomic, #books{} = Book} ->
            {ok, Book};
        {aborted, not_found} ->
            {error, not_found};
        {aborted, Reason} ->
            {error, Reason}
    end.

%% Delete a book by ID.
-spec delete(integer()) -> ok | {error, not_found | term()}.
delete(Id) when is_integer(Id) ->
    F = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                mnesia:abort(not_found);
            [#books{}] ->
                ok = mnesia:delete(?TABLE, Id, write),
                deleted
        end
    end,
    case mnesia:transaction(F) of
        {atomic, deleted} ->
            ok;
        {aborted, not_found} ->
            {error, not_found};
        {aborted, Reason} ->
            {error, Reason}
    end.

%% Remove all books and reset the ID counter. Intended for tests.
%%
%% NOTE: mnesia:clear_table/1 starts its own transaction, so it must
%% NOT be wrapped in mnesia:transaction/1 here — doing so aborts with
%% {aborted, nested_transaction} (see mnesia:clear_table/1 source).
-spec clear() -> ok | {error, term()}.
clear() ->
    case mnesia:clear_table(?TABLE) of
        {atomic, ok} ->
            sync_counter();
        Other ->
            {error, Other}
    end.

%% -- Conversion -----------------------------------------------------------------------------------------------------

%% Represent a book as a map with binary keys, suitable for JSON
%% encoding. Missing year/isbn are represented as the atom `null',
%% which jsx encodes as JSON null.
-spec to_map(book()) -> map().
to_map(#books{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    #{
        <<"id">> => Id,
        <<"title">> => Title,
        <<"author">> => Author,
        <<"year">> => json_or_null(Year),
        <<"isbn">> => json_or_null(Isbn)
    }.

json_or_null(undefined) ->
    null;
json_or_null(Value) ->
    Value.

%% -- String helpers -------------------------------------------------------------------------------------------------

%% ASCII-only lowercase over a binary. Deliberately NOT
%% string:lowercase/1, which would mangle UTF-8 multi-byte sequences.
to_lower_ascii(Bin) when is_binary(Bin) ->
    list_to_binary(lower_list(binary_to_list(Bin))).

lower_list([C | T]) when C >= $A, C =< $Z ->
    [(C + 32) | lower_list(T)];
lower_list([C | T]) ->
    [C | lower_list(T)];
lower_list([]) ->
    [].