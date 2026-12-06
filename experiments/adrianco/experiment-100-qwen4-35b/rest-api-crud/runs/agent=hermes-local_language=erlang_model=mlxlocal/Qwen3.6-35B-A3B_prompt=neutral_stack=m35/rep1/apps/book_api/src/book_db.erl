%%%-------------------------------------------------------------------
%% @doc Book database module using a simple JSON file store
%% @end
%%%-------------------------------------------------------------------
-module(book_db).

-export([
    init/0,
    create_table/0,
    insert_book/1,
    get_all_books/0,
    get_all_books_by_author/1,
    get_book/1,
    update_book/2,
    delete_book/1,
    close/0
]).

-define(TABLE, books).
-define(DB_FILE, "books.db").

%% Record definition
-record(book, {
    id,
    title,
    author,
    year,
    isbn
}).

%% -------------------------------------------------------------------
%% API
%% -------------------------------------------------------------------

%% @doc Initialize the database
init() ->
    create_table(),
    ok.

%% @doc Create the books table (initialize the data file)
create_table() ->
    case file:consult(?DB_FILE) of
        {ok, [{?TABLE, _}]} -> ok;
        _ ->
            case file:write_file(?DB_FILE, iolist_to_binary(io_lib:format("~p.", [{?TABLE, []}]))) of
                ok -> ok;
                Err -> {error, Err}
            end
    end.

%% @doc Get the current books list
get_books_list() ->
    case file:consult(?DB_FILE) of
        {ok, [{?TABLE, Books}]} -> Books;
        {error, enoent} ->
            create_table(),
            get_books_list();
        Other ->
            {error, Other}
    end.

%% @doc Save the books list
save_books_list(Books) ->
    ok = file:write_file(?DB_FILE, iolist_to_binary(io_lib:format("~p.", [{?TABLE, Books}]))),
    ok.

%% @doc Insert a new book. Returns {ok, Id} or {error, Reason}
insert_book(Props) ->
    Title = maps_get(title, Props, missing),
    Author = maps_get(author, Props, missing),
    Year = maps_get(year, Props, undefined),
    ISBN = maps_get(isbn, Props, undefined),
    case Title of
        missing -> {error, "title is required"};
        [] -> {error, "title is required"};
        _ ->
            case Author of
                missing -> {error, "author is required"};
                [] -> {error, "author is required"};
                _ ->
                    Books = get_books_list(),
                    MaxId = case Books of
                        [] -> 0;
                        _ -> lists:max([B#book.id || B <- Books])
                    end,
                    NewId = MaxId + 1,
                    NewBook = #book{id = NewId, title = Title, author = Author, year = Year, isbn = ISBN},
                    save_books_list(Books ++ [NewBook]),
                    {ok, NewId}
            end
    end.

%% @doc Get all books
get_all_books() ->
    Books = get_books_list(),
    {ok, lists:map(fun book_to_map/1, Books)}.

%% @doc Get all books by author (case-insensitive partial match)
get_all_books_by_author(Author) ->
    Books = get_books_list(),
    AuthorLower = string:lowercase(Author),
    Filtered = lists:filter(fun(#book{author = A}) ->
        AuthorStr = binary_to_list(A),
        string:str(string:lowercase(AuthorStr), AuthorLower) =/= 0
    end, Books),
    {ok, lists:map(fun book_to_map/1, Filtered)}.

%% @doc Get a single book by ID
get_book(ReqId) ->
    Books = get_books_list(),
    case lists:filter(fun(#book{id = BId}) -> BId =:= ReqId; (_) -> false end, Books) of
        [Book] -> {ok, book_to_map(Book)};
        [] -> {error, not_found}
    end.

%% @doc Update a book by ID. Props with undefined values are left unchanged.
update_book(ReqId, Props) ->
    Books = get_books_list(),
    case lists:filter(fun(#book{id = BId}) -> BId =:= ReqId; (_) -> false end, Books) of
        [OldBook] ->
            NewTitle = maps_get(title, Props, undefined),
            NewAuthor = maps_get(author, Props, undefined),
            NewYear = maps_get(year, Props, undefined),
            NewISBN = maps_get(isbn, Props, undefined),
            Updated = OldBook#book{
                title = if NewTitle =/= undefined -> NewTitle; true -> OldBook#book.title end,
                author = if NewAuthor =/= undefined -> NewAuthor; true -> OldBook#book.author end,
                year = if NewYear =/= undefined -> NewYear; true -> OldBook#book.year end,
                isbn = if NewISBN =/= undefined -> NewISBN; true -> OldBook#book.isbn end
            },
            NewBooks = [case B#book.id =:= ReqId of true -> Updated; false -> B end || B <- Books],
            save_books_list(NewBooks),
            {ok, book_to_map(Updated)};
        [] ->
            {error, not_found}
    end.

%% @doc Delete a book by ID. Returns ok or {error, not_found}
delete_book(ReqId) ->
    Books = get_books_list(),
    case lists:filter(fun(#book{id = BId}) -> BId =:= ReqId; (_) -> false end, Books) of
        [_] ->
            NewBooks = lists:filter(fun(#book{id = BId}) -> BId =/= ReqId; (_) -> true end, Books),
            save_books_list(NewBooks),
            ok;
        [] ->
            {error, not_found}
    end.

%% @doc Close the database connection
close() ->
    ok.

%% -------------------------------------------------------------------
%% Internal helpers
%% -------------------------------------------------------------------

book_to_map(#book{id = Id, title = Title, author = Author, year = Year, isbn = ISBN}) ->
    #{id => Id, title => Title, author => Author, year => Year, isbn => ISBN}.

maps_get(Key, Map, Default) ->
    case maps:find(Key, Map) of
        {ok, Val} -> Val;
        error -> Default
    end.
