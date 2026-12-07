-module(books_store).

%% Book collection storage backed by Mnesia (Erlang's built-in embedded
%% database), with an ETS-backed dense integer ID counter.
%%
%% All public functions take/return maps with BINARY keys (the shape
%% produced by json:decode/1), except IDs which are integers.

-export([
    init/1,
    reset/0,
    validate/1,
    create_book/1,
    get_book/1,
    list_books/0,
    list_books/1,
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

-define(TABLE, books).
-define(COUNTER_TAB, books_id_counter).
-define(COUNTER_KEY, next_id).

%% ---- lifecycle --------------------------------------------------------

%% Ensures Mnesia is running (bootstrapping a schema under Dir if it is not),
%% that the books table exists, and that the ID counter is in sync with any
%% data already on disk.
init(Dir) ->
    case mnesia:system_info(is_running) of
        no -> bootstrap(Dir);
        _Running -> ok
    end,
    ok = ensure_table(),
    ok = mnesia:wait_for_tables([?TABLE], 15000),
    ok = ensure_counter(),
    ok = resync_counter(),
    ok.

bootstrap(Dir) ->
    ok = filelib:ensure_dir(filename:join(Dir, "schema_placeholder")),
    _ = application:load(mnesia),
    ok = application:set_env(mnesia, dir, Dir),
    case mnesia:create_schema([node()]) of
        ok -> ok;
        {error, {_, {already_exists, _}}} -> ok
    end,
    mnesia:start().

ensure_table() ->
    case mnesia:create_table(?TABLE, [
            {attributes, record_info(fields, book)},
            {record_name, book},
            {disc_copies, [node()]}
        ]) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, ?TABLE}} -> ok
    end.

ensure_counter() ->
    case ets:info(?COUNTER_TAB) of
        undefined ->
            %% ets:new/1 returns the table NAME for named tables (not true).
            ?COUNTER_TAB = ets:new(?COUNTER_TAB, [named_table, public, set]),
            true = ets:insert(?COUNTER_TAB, {?COUNTER_KEY, 0}),
            ok;
        _Info ->
            ok
    end.

next_id() ->
    ets:update_counter(?COUNTER_TAB, ?COUNTER_KEY, 1).

%% disc_copies tables load from disk asynchronously, so after (re)start the
%% counter is lifted past the highest stored key to guarantee IDs are never
%% reused while old records are still loading.
resync_counter() ->
    case mnesia:transaction(fun() ->
            lists:max([0 | [K || {book, K} <- mnesia:all_keys(?TABLE)]])
        end) of
        {atomic, Max} when is_integer(Max) ->
            Current = case ets:lookup(?COUNTER_TAB, ?COUNTER_KEY) of
                          [{_, V}] -> V;
                          [] -> 0
                      end,
            case Max > Current of
                true -> true = ets:insert(?COUNTER_TAB, {?COUNTER_KEY, Max});
                false -> ok
            end;
        _Other ->
            ok
    end.

%% Wipe all data and restart IDs at 1 (used by the test suites).
reset() ->
    %% clear_table/1 runs its OWN transaction: never wrap it in one.
    %% (OTP 29 returns {atomic, ok}; older releases return ok.)
    case mnesia:clear_table(?TABLE) of
        ok -> ok;
        {atomic, ok} -> ok
    end,
    true = ets:insert(?COUNTER_TAB, {?COUNTER_KEY, 0}),
    ok.

%% ---- validation -------------------------------------------------------

%% Validate and normalise untrusted input (a decoded JSON object with binary
%% keys). On success returns a map that always has title, author, year and
%% isbn keys (year/isbn may be undefined). On failure returns
%% {error, Message} with a human-readable binary message.
validate(Map) when is_map(Map) ->
    try
        Title = required_text(maps:get(<<"title">>, Map, undefined),
                              <<"title is required">>),
        Author = required_text(maps:get(<<"author">>, Map, undefined),
                               <<"author is required">>),
        Year = optional_year(maps:get(<<"year">>, Map, undefined)),
        Isbn = optional_isbn(maps:get(<<"isbn">>, Map, undefined)),
        {ok, #{<<"title">> => Title,
               <<"author">> => Author,
               <<"year">> => Year,
               <<"isbn">> => Isbn}}
    catch
        throw:{invalid, Msg} -> {error, Msg}
    end;
validate(_NotAMap) ->
    {error, <<"request body must be a JSON object">>}.

required_text(Value, Msg) when is_binary(Value) ->
    %% string:trim on a byte list only strips ASCII whitespace, which keeps
    %% multi-byte UTF-8 content intact.
    Trimmed = list_to_binary(string:trim(binary_to_list(Value))),
    case Trimmed of
        <<>> -> throw({invalid, Msg});
        _ -> Trimmed
    end;
required_text(_Value, Msg) ->
    throw({invalid, Msg}).

optional_year(undefined) -> undefined;
optional_year(null) -> undefined;
optional_year(Year) when is_integer(Year) -> Year;
optional_year(Year) when is_binary(Year) ->
    case parse_integer(string:trim(binary_to_list(Year))) of
        {ok, N} -> N;
        error -> throw({invalid, <<"year must be an integer">>})
    end;
optional_year(_Other) ->
    throw({invalid, <<"year must be an integer">>}).

optional_isbn(undefined) -> undefined;
optional_isbn(null) -> undefined;
optional_isbn(Isbn) when is_binary(Isbn) ->
    Trimmed = list_to_binary(string:trim(binary_to_list(Isbn))),
    case Trimmed of
        <<>> -> undefined;
        _ -> Trimmed
    end;
optional_isbn(Isbn) when is_integer(Isbn) ->
    integer_to_binary(Isbn);
optional_isbn(_Other) ->
    throw({invalid, <<"isbn must be a string">>}).

parse_integer(S) ->
    try list_to_integer(S) of
        N -> {ok, N}
    catch
        error:badarg -> error
    end.

%% ---- CRUD -------------------------------------------------------------

create_book(Params) ->
    case validate(Params) of
        {error, _} = Error ->
            Error;
        {ok, #{<<"title">> := Title, <<"author">> := Author,
               <<"year">> := Year, <<"isbn">> := Isbn}} ->
            Book = #book{id = next_id(), title = Title, author = Author,
                         year = Year, isbn = Isbn},
            case mnesia:transaction(fun() -> mnesia:write(?TABLE, Book, write) end) of
                {atomic, ok} -> {ok, book_to_map(Book)};
                {aborted, Reason} -> {error, Reason}
            end
    end.

get_book(Id) when is_integer(Id), Id > 0 ->
    case mnesia:transaction(fun() -> mnesia:read(?TABLE, Id, read) end) of
        {atomic, [#book{} = Book]} -> {ok, book_to_map(Book)};
        {atomic, []} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end;
get_book(_Invalid) ->
    {error, not_found}.

list_books() ->
    {atomic, Books} = mnesia:transaction(fun() ->
        lists:sort(fun(#book{id = A}, #book{id = B}) -> A < B end,
                   mnesia:foldl(fun(B, Acc) -> [B | Acc] end, [], ?TABLE))
    end),
    [book_to_map(B) || B <- Books].

%% Case-insensitive substring match on the author field.
%% An empty filter lists all books.
list_books(<<>>) ->
    list_books();
list_books(AuthorFilter) when is_binary(AuthorFilter) ->
    Needle = ascii_lower(binary_to_list(AuthorFilter)),
    [Book || Book = #{<<"author">> := Author} <- list_books(),
             string:str(ascii_lower(binary_to_list(Author)), Needle) =/= 0].

update_book(Id, Params) when is_integer(Id), Id > 0 ->
    case validate(Params) of
        {error, _} = Error ->
            Error;
        {ok, #{<<"title">> := Title, <<"author">> := Author,
               <<"year">> := Year, <<"isbn">> := Isbn}} ->
            Fun = fun() ->
                case mnesia:read(?TABLE, Id, write) of
                    [] ->
                        missing;
                    [#book{}] ->
                        Book = #book{id = Id, title = Title, author = Author,
                                     year = Year, isbn = Isbn},
                        ok = mnesia:write(?TABLE, Book, write),
                        {ok, Book}
                end
            end,
            case mnesia:transaction(Fun) of
                {atomic, {ok, Book}} -> {ok, book_to_map(Book)};
                {atomic, missing} -> {error, not_found};
                {aborted, Reason} -> {error, Reason}
            end
    end;
update_book(_Id, _Params) ->
    {error, not_found}.

delete_book(Id) when is_integer(Id), Id > 0 ->
    Fun = fun() ->
        case mnesia:read(?TABLE, Id, write) of
            [] ->
                missing;
            [_] ->
                ok = mnesia:delete(?TABLE, Id, write),
                deleted
        end
    end,
    case mnesia:transaction(Fun) of
        {atomic, deleted} -> ok;
        {atomic, missing} -> {error, not_found};
        {aborted, Reason} -> {error, Reason}
    end;
delete_book(_Invalid) ->
    {error, not_found}.

%% ---- internal ---------------------------------------------------------

book_to_map(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    #{<<"id">> => Id,
      <<"title">> => Title,
      <<"author">> => Author,
      <<"year">> => null_or(Year),
      <<"isbn">> => null_or(Isbn)}.

%% json:encode(undefined) would serialise as the STRING "undefined";
%% the null atom is what produces JSON null.
null_or(undefined) -> null;
null_or(Value) -> Value.

%% ASCII-only case folding on a byte list: bytes >= 128 (UTF-8 continuation
%% and lead bytes) are outside 'A'..'Z' and pass through untouched.
ascii_lower(List) when is_list(List) ->
    string:to_lower(List).