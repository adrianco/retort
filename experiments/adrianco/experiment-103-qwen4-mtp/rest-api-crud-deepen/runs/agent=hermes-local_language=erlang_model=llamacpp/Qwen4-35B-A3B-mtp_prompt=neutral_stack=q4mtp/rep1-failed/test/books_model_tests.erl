%% @doc Unit tests for the pure book-domain logic (validation + JSON mapping).
-module(books_model_tests).

-include_lib("eunit/include/eunit.hrl").
-include("books.hrl").

validate_full_book_test() ->
    {ok, Book} = books_model:validate_book(#{
        <<"title">> => <<"Dune">>,
        <<"author">> => <<"Frank Herbert">>,
        <<"year">> => 1965,
        <<"isbn">> => <<"978-0441013593">>
    }),
    ?assertEqual(<<"Dune">>, maps:get(title, Book)),
    ?assertEqual(<<"Frank Herbert">>, maps:get(author, Book)),
    ?assertEqual(1965, maps:get(year, Book)),
    ?assertEqual(<<"978-0441013593">>, maps:get(isbn, Book)).

validate_minimal_book_test() ->
    {ok, Book} = books_model:validate_book(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>}),
    ?assertEqual(undefined, maps:get(year, Book)),
    ?assertEqual(undefined, maps:get(isbn, Book)).

validate_trims_whitespace_test() ->
    {ok, Book} = books_model:validate_book(#{<<"title">> => <<"  Dune  ">>, <<"author">> => <<"\tFrank\n">>}),
    ?assertEqual(<<"Dune">>, maps:get(title, Book)),
    ?assertEqual(<<"Frank">>, maps:get(author, Book)).

validate_missing_title_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"author">> => <<"Y">>})).

validate_missing_author_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => <<"X">>})).

validate_empty_title_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => <<"   ">>, <<"author">> => <<"Y">>})).

validate_null_title_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => null, <<"author">> => <<"Y">>})).

validate_non_string_title_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => 42, <<"author">> => <<"Y">>})).

validate_non_object_test() ->
    ?assertMatch({error, _}, books_model:validate_book([1, 2, 3])),
    ?assertMatch({error, _}, books_model:validate_book(<<"str">>)),
    ?assertMatch({error, _}, books_model:validate_book(42)).

validate_year_as_digit_string_test() ->
    {ok, Book} = books_model:validate_book(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>, <<"year">> => <<"1965">>}),
    ?assertEqual(1965, maps:get(year, Book)).

validate_bad_year_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>, <<"year">> => <<"abc">>})),
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>, <<"year">> => 19.65})).

validate_bad_isbn_test() ->
    ?assertMatch({error, _}, books_model:validate_book(#{<<"title">> => <<"X">>, <<"author">> => <<"Y">>, <<"isbn">> => 123})).

trim_test() ->
    ?assertEqual(<<"abc">>, books_model:trim(<<"  abc  ">>)),
    ?assertEqual(<<"éx">>, books_model:trim(<<"\téx\n">>)).

to_json_renders_null_for_absent_test() ->
    Rec = #book{id = 1, title = <<"T">>, author = <<"A">>, year = 1999, isbn = undefined},
    Json = books_model:to_json(Rec),
    ?assertEqual(1, maps:get(<<"id">>, Json)),
    ?assertEqual(<<"T">>, maps:get(<<"title">>, Json)),
    ?assertEqual(1999, maps:get(<<"year">>, Json)),
    ?assertEqual(null, maps:get(<<"isbn">>, Json)),
    %% and it round-trips through the JSON encoder
    ?assertEqual(Json, json:decode(iolist_to_binary(json:encode(Json)))).

parse_id_test() ->
    ?assertEqual({ok, 42}, books_model:parse_id(<<"42">>)),
    ?assertEqual(error, books_model:parse_id(<<"abc">>)),
    ?assertEqual(error, books_model:parse_id(<<"">>)),
    ?assertEqual(error, books_model:parse_id(<<"1.5">>)).