%%%-------------------------------------------------------------------
%% @doc Book API unit tests
%% Tests the database module directly
%% @end
%%%-------------------------------------------------------------------
-module(book_api_test).

-include_lib("eunit/include/eunit.hrl").

%% -------------------------------------------------------------------
%% Test suite
%% -------------------------------------------------------------------

book_api_test_() ->
    {
        setup,
        fun setup/0,
        fun teardown/1,
        [
            {"create and get book", fun create_and_get_book_test/0},
            {"list all books", fun list_books_test/0},
            {"update book", fun update_book_test/0},
            {"delete book", fun delete_book_test/0},
            {"filter by author", fun filter_by_author_test/0},
            {"validation - missing title", fun validation_missing_title_test/0},
            {"validation - missing author", fun validation_missing_author_test/0},
            {"get non-existent book", fun get_not_found_test/0},
            {"delete non-existent book", fun delete_not_found_test/0}
        ]
    }.

%% -------------------------------------------------------------------
%% Setup/Teardown
%% -------------------------------------------------------------------

setup() ->
    %% Remove any existing database file
    _ = file:delete("books.db"),
    %% Initialize the database
    ok = book_db:init(),
    ok.

teardown(_) ->
    %% Clean up test database
    _ = file:delete("books.db"),
    ok.

%% -------------------------------------------------------------------
%% Tests
%% -------------------------------------------------------------------

create_and_get_book_test() ->
    %% Create a book
    {ok, Id} = book_db:insert_book(#{
        title => <<"The Great Gatsby">>,
        author => <<"F. Scott Fitzgerald">>,
        year => 1925,
        isbn => <<"978-0743273565">>
    }),
    ?assert(is_integer(Id)),
    ?assert(Id > 0),
    %% Get the book back
    {ok, Book} = book_db:get_book(Id),
    ?assertMatch(#{title := <<"The Great Gatsby">>}, Book),
    ?assertMatch(#{author := <<"F. Scott Fitzgerald">>}, Book),
    ?assertMatch(#{year := 1925}, Book),
    ?assertMatch(#{isbn := <<"978-0743273565">>}, Book),
    ?assertMatch(#{id := Id}, Book),
    ok.

list_books_test() ->
    %% Create multiple books
    {ok, _} = book_db:insert_book(#{title => <<"1984">>, author => <<"George Orwell">>, year => 1949}),
    {ok, _} = book_db:insert_book(#{title => <<"Animal Farm">>, author => <<"George Orwell">>, year => 1945}),
    {ok, _} = book_db:insert_book(#{title => <<"Fahrenheit 451">>, author => <<"Ray Bradbury">>, year => 1953}),
    %% List all books
    {ok, Books} = book_db:get_all_books(),
    ?assert(is_list(Books)),
    ?assert(length(Books) >= 3),
    ok.

update_book_test() ->
    %% Create a book
    {ok, Id} = book_db:insert_book(#{
        title => <<"Brave New World">>,
        author => <<"Aldous Huxley">>,
        year => 1932
    }),
    %% Update the title
    {ok, Updated} = book_db:update_book(Id, #{title => <<"Brave New World (Revised)">>}),
    ?assertMatch(#{title := <<"Brave New World (Revised)">>}, Updated),
    ?assertMatch(#{author := <<"Aldous Huxley">>}, Updated),
    ?assertMatch(#{year := 1932}, Updated),
    ok.

delete_book_test() ->
    %% Create a book
    {ok, Id} = book_db:insert_book(#{
        title => <<"The Catcher in the Rye">>,
        author => <<"J.D. Salinger">>
    }),
    %% Delete it
    ?assertEqual(ok, book_db:delete_book(Id)),
    %% Verify it's gone
    {error, not_found} = book_db:get_book(Id),
    ok.

filter_by_author_test() ->
    %% Create books with different authors
    book_db:insert_book(#{title => <<"1984">>, author => <<"George Orwell">>}),
    book_db:insert_book(#{title => <<"Animal Farm">>, author => <<"George Orwell">>}),
    book_db:insert_book(#{title => <<"Fahrenheit 451">>, author => <<"Ray Bradbury">>}),
    %% Filter by author
    {ok, OrwellBooks} = book_db:get_all_books_by_author("Orwell"),
    ?assert(length(OrwellBooks) >= 2),
    %% All returned books should have Orwell in the author
    true = lists:all(fun(B) ->
        Author = maps:get(author, B),
        AuthorStr = binary_to_list(Author),
        string:str(string:lowercase(AuthorStr), "orwell") =/= 0
    end, OrwellBooks),
    ok.

validation_missing_title_test() ->
    %% Try to create a book without title
    {error, _} = book_db:insert_book(#{
        author => <<"Some Author">>
    }),
    ok.

validation_missing_author_test() ->
    %% Try to create a book without author
    {error, _} = book_db:insert_book(#{
        title => <<"Some Title">>
    }),
    ok.

get_not_found_test() ->
    %% Try to get a non-existent book
    {error, not_found} = book_db:get_book(99999),
    ok.

delete_not_found_test() ->
    %% Try to delete a non-existent book
    {error, not_found} = book_db:delete_book(99999),
    ok.
