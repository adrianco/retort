%% @doc Storage layer for the book collection, backed by Mnesia
%% (Erlang/OTP's built-in embedded database).
%%
%% All functions are synchronous and transactional. Records are returned
%% as opaque `book()' terms; use `to_map/1' to get the JSON-shaped
%% representation (binary keys).
-module(books_store).

-export([
    init/1,
    create/1,
    list/0,
    list_by_author/1,
    get/1,
    update/2,
    delete/1,
    reset/0,
    to_map/1
]).

-export_type([book/0]).

-define(TABLE, books).
-define(COUNTERS, books_counters).
-define(COUNTER_KEY, books).
-define(WAIT_TIMEOUT, 10000).

-record(book, {
    id :: integer(),
    title :: binary(),
    author :: binary(),
    year :: integer() | undefined,
    isbn :: binary() | undefined,
    created_at :: integer(),
    updated_at :: integer()
}).

-opaque book() :: #book{}.

-record(counter, {
    name :: atom(),
    value :: integer()
}).

%% --------------------------------------------------------------------
%% API
%% --------------------------------------------------------------------

%% @doc Initialise the Mnesia database rooted at `Dir' and make sure
%% the books tables exist and are loaded.
%%
%% Idempotent: if Mnesia is already running (for example because a
%% previous call or another component started it), the running system
%% is reused and only missing tables are created.
-spec init(Dir :: string() | binary()) -> ok | {error, term()}.
init(Dir) ->
    DirStr = to_string(Dir),
    ok = filelib:ensure_dir(filename:join(DirStr, "placeholder")),
    ok = application:set_env(mnesia, dir, DirStr),
    %% The schema must be created *before* Mnesia starts; once Mnesia
    %% is running, create_schema/1 always reports already_exists.
    case mnesia:create_schema([node()]) of
        ok -> ok;
        {error, {_, {already_exists, _}}} -> ok
    end,
    case start_mnesia() of
        ok -> ensure_tables();
        {error, Reason} -> {error, Reason}
    end.

start_mnesia() ->
    case application:ensure_all_started(mnesia) of
        {ok, _Started} -> ok;
        {error, Reason} -> {error, {mnesia_start_failed, Reason}}
    end.

ensure_tables() ->
    case create_table(?TABLE, record_info(fields, book), book, [{disc_copies, [node()]}]) of
        ok ->
            case create_table(?COUNTERS, record_info(fields, counter), counter,
                              [{disc_copies, [node()]}]) of
                ok -> wait_for_tables();
                Error -> Error
            end;
        Error ->
            Error
    end.

%% @doc Create a book. `Props' must contain `title' and `author'
%% (binaries) and may contain `year' (integer) and `isbn' (binary).
-spec create(Props :: map()) -> {ok, book()} | {error, term()}.
create(Props) when is_map(Props) ->
    Title = maps:get(title, Props),
    Author = maps:get(author, Props),
    Year = maps:get(year, Props, undefined),
    Isbn = maps:get(isbn, Props, undefined),
    Now = erlang:system_time(millisecond),
    Fun = fun() ->
        Id = next_id(),
        Book = #book{
            id = Id,
            title = Title,
            author = Author,
            year = Year,
            isbn = Isbn,
            created_at = Now,
            updated_at = Now
        },
        ok = mnesia:write(?TABLE, Book, write),
        Book
    end,
    case mnesia:transaction(Fun) of
        {atomic, Book} -> {ok, Book};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Return all books, ordered by id.
-spec list() -> {ok, [book()]} | {error, term()}.
list() ->
    Fun = fun() -> mnesia:match_object(?TABLE, #book{_ = '_'}, read) end,
    case mnesia:transaction(Fun) of
        {atomic, Books} -> {ok, sort_by_id(Books)};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Return books whose author contains `Filter' as a substring,
%% ignoring case. An empty/blank filter matches every book.
-spec list_by_author(Filter :: binary()) -> {ok, [book()]} | {error, term()}.
list_by_author(Filter) ->
    case list() of
        {ok, Books} ->
            NormFilter = normalize(Filter),
            {ok, [Book || Book <- Books, matches_author(Book, NormFilter)]};
        Error ->
            Error
    end.

%% @doc Fetch a single book by id.
-spec get(Id :: integer()) -> {ok, book()} | {error, not_found} | {error, term()}.
get(Id) ->
    Fun = fun() -> mnesia:read(?TABLE, Id, read) end,
    case mnesia:transaction(Fun) of
        {atomic, [Book]} -> {ok, Book};
        {atomic, []} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Replace the mutable fields of a book. `Props' has the same
%% shape as for `create/1'. Returns `{error, not_found}' if the id
%% does not exist.
-spec update(Id :: integer(), Props :: map()) ->
    {ok, book()} | {error, not_found} | {error, term()}.
update(Id, Props) when is_map(Props) ->
    Title = maps:get(title, Props),
    Author = maps:get(author, Props),
    Year = maps:get(year, Props, undefined),
    Isbn = maps:get(isbn, Props, undefined),
    Now = erlang:system_time(millisecond),
    Fun = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                {error, not_found};
            [Old] ->
                Book = Old#book{
                    title = Title,
                    author = Author,
                    year = Year,
                    isbn = Isbn,
                    updated_at = Now
                },
                ok = mnesia:write(?TABLE, Book, write),
                {ok, Book}
        end
    end,
    case mnesia:transaction(Fun) of
        {atomic, Result} -> Result;
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Delete a book by id.
-spec delete(Id :: integer()) -> ok | {error, not_found} | {error, term()}.
delete(Id) ->
    Fun = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                {error, not_found};
            [_Book] ->
                ok = mnesia:delete(?TABLE, Id, write),
                ok
        end
    end,
    case mnesia:transaction(Fun) of
        {atomic, Result} -> Result;
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Remove every book and reset the id counter. Intended for tests
%% and development; not part of the HTTP API.
-spec reset() -> ok | {error, term()}.
reset() ->
    Fun = fun() ->
        mnesia:clear_table(?TABLE),
        case mnesia:read(?COUNTERS, ?COUNTER_KEY, write) of
            [] -> ok;
            [_Counter] -> mnesia:delete(?COUNTERS, ?COUNTER_KEY, write)
        end
    end,
    case mnesia:transaction(Fun) of
        {atomic, _Result} -> ok;
        {aborted, Reason} -> {error, Reason}
    end.

%% @doc Convert a book record into the map used for JSON responses.
%% `year' and `isbn' are `null' (the jsx null atom) when unset.
-spec to_map(book()) -> map().
to_map(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    #{
        <<"id">> => Id,
        <<"title">> => Title,
        <<"author">> => Author,
        <<"year">> => null_or(Year),
        <<"isbn">> => null_or(Isbn)
    }.

%% --------------------------------------------------------------------
%% Internal
%% --------------------------------------------------------------------

create_table(Table, Attributes, Rec, ExtraOpts) ->
    Opts = [{attributes, Attributes}, {record_name, Rec} | ExtraOpts],
    case mnesia:create_table(Table, Opts) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, Table}} -> ok;
        {aborted, Reason} -> {error, Reason}
    end.

%% disc_copies tables are loaded lazily after (re)start; make sure they
%% are fully loaded before serving traffic.
wait_for_tables() ->
    case mnesia:wait_for_tables([?TABLE, ?COUNTERS], ?WAIT_TIMEOUT) of
        ok -> ok;
        {error, Reason} -> {error, {tables_not_loaded, Reason}};
        {timeout, Tables} -> {error, {tables_not_loaded, timeout, Tables}}
    end.

%% Must run inside a Mnesia transaction (takes a write lock on the
%% counter row, so concurrent creates never reuse an id).
next_id() ->
    case mnesia:read(?COUNTERS, ?COUNTER_KEY, write) of
        [] ->
            ok = mnesia:write(?COUNTERS, #counter{name = ?COUNTER_KEY, value = 1}, write),
            1;
        [#counter{value = Value}] ->
            ok = mnesia:write(?COUNTERS, #counter{name = ?COUNTER_KEY, value = Value + 1}, write),
            Value + 1
    end.

sort_by_id(Books) ->
    lists:sort(fun(A, B) -> A#book.id < B#book.id end, Books).

matches_author(#book{author = Author}, NormFilter) ->
    case binary:match(normalize(Author), NormFilter) of
        nomatch -> false;
        {_Position, _Length} -> true
    end.

normalize(Value) when is_binary(Value) ->
    list_to_binary(string:lowercase(binary_to_list(Value)));
normalize(_Value) ->
    <<>>.

null_or(undefined) -> null;
null_or(Value) -> Value.

to_string(Value) when is_list(Value) -> Value;
to_string(Value) when is_binary(Value) -> binary_to_list(Value).