-module(books_json_tests).

-include_lib("eunit/include/eunit.hrl").

%% Unit tests for the pure JSON encoding/validation layer (no HTTP, no
%% storage involved).

%% -- validate_create/1 ------------------------------------------------------

validate_create_full_test() ->
    Payload = #{
        <<"title">> => <<"Dune">>,
        <<"author">> => <<"Frank Herbert">>,
        <<"year">> => 1965,
        <<"isbn">> => <<"978-0441013593">>
    },
    ?assertEqual(
        {ok, #{
            title => <<"Dune">>,
            author => <<"Frank Herbert">>,
            year => 1965,
            isbn => <<"978-0441013593">>
        }},
        books_json:validate_create(Payload)
    ).

validate_create_trims_whitespace_test() ->
    {ok, Book} = books_json:validate_create(
        #{<<"title">> => <<"  Dune\n">>, <<"author">> => <<"FH">>}
    ),
    ?assertEqual(<<"Dune">>, maps:get(title, Book)).

validate_create_requires_title_test() ->
    ?assertEqual(
        {error, <<"title is required">>},
        books_json:validate_create(#{<<"author">> => <<"X">>})
    ).

validate_create_requires_author_test() ->
    ?assertEqual(
        {error, <<"author is required">>},
        books_json:validate_create(#{<<"title">> => <<"X">>})
    ).

validate_create_rejects_blank_title_test() ->
    ?assertMatch(
        {error, <<"title is required">>},
        books_json:validate_create(#{<<"title">> => <<"   ">>, <<"author">> => <<"X">>})
    ).

validate_create_rejects_null_title_test() ->
    ?assertMatch(
        {error, <<"title is required">>},
        books_json:validate_create(#{<<"title">> => null, <<"author">> => <<"X">>})
    ).

validate_create_rejects_non_string_title_test() ->
    ?assertMatch(
        {error, <<"title must be a string">>},
        books_json:validate_create(#{<<"title">> => 42, <<"author">> => <<"X">>})
    ).

validate_create_coerces_string_year_test() ->
    {ok, Book} = books_json:validate_create(
        #{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"1965">>}
    ),
    ?assertEqual(1965, maps:get(year, Book)).

validate_create_rejects_bad_year_test() ->
    ?assertMatch(
        {error, <<"year must be an integer">>},
        books_json:validate_create(
            #{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"soon">>}
        )
    ).

validate_create_rejects_float_year_test() ->
    ?assertMatch(
        {error, <<"year must be an integer">>},
        books_json:validate_create(
            #{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => 1965.5}
        )
    ).

validate_create_null_year_is_undefined_test() ->
    {ok, Book} = books_json:validate_create(
        #{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => null}
    ),
    ?assertEqual(undefined, maps:get(year, Book)).

validate_create_optional_fields_default_undefined_test() ->
    {ok, Book} = books_json:validate_create(
        #{<<"title">> => <<"T">>, <<"author">> => <<"A">>}
    ),
    ?assertEqual(undefined, maps:get(year, Book)),
    ?assertEqual(undefined, maps:get(isbn, Book)).

validate_create_rejects_non_object_test() ->
    ?assertMatch({error, _}, books_json:validate_create([1, 2])).

%% -- validate_update/1 ------------------------------------------------------

validate_update_partial_test() ->
    ?assertEqual(
        {ok, #{title => <<"New">>}},
        books_json:validate_update(#{<<"title">> => <<"New">>})
    ).

validate_update_null_year_clears_test() ->
    ?assertEqual(
        {ok, #{year => undefined}},
        books_json:validate_update(#{<<"year">> => null})
    ).

validate_update_empty_test() ->
    ?assertEqual({ok, #{}}, books_json:validate_update(#{})).

validate_update_rejects_bad_title_test() ->
    ?assertMatch(
        {error, <<"title must be a string">>},
        books_json:validate_update(#{<<"title">> => 42})
    ).

validate_update_rejects_blank_title_test() ->
    ?assertMatch(
        {error, <<"title is required">>},
        books_json:validate_update(#{<<"title">> => <<"  ">>, <<"author">> => <<"X">>})
    ).

validate_update_rejects_non_object_test() ->
    ?assertMatch({error, _}, books_json:validate_update(<<"nope">>)).

%% -- decode/1, encode/1, book_to_json/1 -------------------------------------

decode_object_test() ->
    ?assertEqual({ok, #{<<"a">> => 1}}, books_json:decode(<<"{\"a\":1}">>)).

decode_invalid_test() ->
    ?assertMatch({error, _}, books_json:decode(<<"this is not json">>)).

decode_empty_test() ->
    ?assertMatch({error, _}, books_json:decode(<<>>)).

decode_non_object_test() ->
    ?assertMatch({error, _}, books_json:decode(<<"[1,2,3]">>)).

roundtrip_test() ->
    Term = #{<<"title">> => <<"Hello">>, <<"n">> => 1},
    ?assertEqual({ok, Term}, books_json:decode(books_json:encode(Term))).

book_to_json_test() ->
    Book = #{id => 7, title => <<"T">>, author => <<"A">>, year => 2000, isbn => undefined},
    ?assertEqual(
        {ok, #{
            <<"id">> => 7,
            <<"title">> => <<"T">>,
            <<"author">> => <<"A">>,
            <<"year">> => 2000,
            <<"isbn">> => null
        }},
        books_json:decode(books_json:encode(books_json:book_to_json(Book)))
    ).

book_to_json_null_year_test() ->
    Book = #{id => 1, title => <<"T">>, author => <<"A">>, year => undefined, isbn => <<"x">>},
    {ok, Json} = books_json:decode(books_json:encode(books_json:book_to_json(Book))),
    ?assertEqual(null, maps:get(<<"year">>, Json)),
    ?assertEqual(<<"x">>, maps:get(<<"isbn">>, Json)).