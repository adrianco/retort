-module(books_validate_tests).

%% Unit tests for the pure input-validation layer.

-include_lib("eunit/include/eunit.hrl").

valid_full_input_test() ->
    Params = #{
        <<"title">> => <<"Dune">>,
        <<"author">> => <<"Frank Herbert">>,
        <<"year">> => 1965,
        <<"isbn">> => <<"978-0441013593">>
    },
    ?assertEqual(
        {ok, #{title => <<"Dune">>, author => <<"Frank Herbert">>, year => 1965, isbn => <<"978-0441013593">>}},
        books_validate:validate(Params)
    ).

minimal_input_test() ->
    Params = #{<<"title">> => <<"Consider Phlebas">>, <<"author">> => <<"Iain M. Banks">>},
    ?assertEqual(
        {ok, #{title => <<"Consider Phlebas">>, author => <<"Iain M. Banks">>, year => undefined, isbn => undefined}},
        books_validate:validate(Params)
    ).

missing_title_test() ->
    ?assertEqual(
        {error, <<"title is required">>},
        books_validate:validate(#{<<"author">> => <<"Someone">>})
    ).

null_title_test() ->
    ?assertEqual(
        {error, <<"title is required">>},
        books_validate:validate(#{<<"title">> => null, <<"author">> => <<"Someone">>})
    ).

blank_title_test() ->
    ?assertEqual(
        {error, <<"title is required">>},
        books_validate:validate(#{<<"title">> => <<"   ">>, <<"author">> => <<"Someone">>})
    ).

title_wrong_type_test() ->
    ?assertEqual(
        {error, <<"title must be a string">>},
        books_validate:validate(#{<<"title">> => 42, <<"author">> => <<"Someone">>})
    ).

missing_author_test() ->
    ?assertEqual(
        {error, <<"author is required">>},
        books_validate:validate(#{<<"title">> => <<"Dune">>})
    ).

blank_author_test() ->
    ?assertEqual(
        {error, <<"author is required">>},
        books_validate:validate(#{<<"title">> => <<"Dune">>, <<"author">> => <<"\t\n">>})
    ).

author_wrong_type_test() ->
    ?assertEqual(
        {error, <<"author must be a string">>},
        books_validate:validate(#{<<"title">> => <<"Dune">>, <<"author">> => [1, 2]})
    ).

title_error_takes_precedence_test() ->
    ?assertEqual(
        {error, <<"title is required">>},
        books_validate:validate(#{<<"year">> => <<"nope">>})
    ).

whitespace_is_trimmed_test() ->
    {ok, Fields} = books_validate:validate(#{<<"title">> => <<"  Dune  ">>, <<"author">> => <<" Frank Herbert ">>}),
    ?assertEqual(<<"Dune">>, maps:get(title, Fields)),
    ?assertEqual(<<"Frank Herbert">>, maps:get(author, Fields)).

year_as_string_test() ->
    {ok, Fields} = books_validate:validate(#{
        <<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"1999">>
    }),
    ?assertEqual(1999, maps:get(year, Fields)).

year_null_test() ->
    {ok, Fields} = books_validate:validate(#{
        <<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => null
    }),
    ?assertEqual(undefined, maps:get(year, Fields)).

year_empty_string_test() ->
    {ok, Fields} = books_validate:validate(#{
        <<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"  ">>
    }),
    ?assertEqual(undefined, maps:get(year, Fields)).

year_float_test() ->
    ?assertEqual(
        {error, <<"year must be an integer">>},
        books_validate:validate(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => 1.5})
    ).

year_garbage_string_test() ->
    ?assertEqual(
        {error, <<"year must be an integer">>},
        books_validate:validate(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"nineteen">>})
    ).

year_partial_string_test() ->
    ?assertEqual(
        {error, <<"year must be an integer">>},
        books_validate:validate(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"year">> => <<"19x9">>})
    ).

isbn_empty_test() ->
    {ok, Fields} = books_validate:validate(#{
        <<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"isbn">> => <<"  ">>
    }),
    ?assertEqual(undefined, maps:get(isbn, Fields)).

isbn_wrong_type_test() ->
    ?assertEqual(
        {error, <<"isbn must be a string">>},
        books_validate:validate(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>, <<"isbn">> => 123})
    ).

not_an_object_test() ->
    ?assertEqual(
        {error, <<"request body must be a JSON object">>},
        books_validate:validate([1, 2, 3])
    ),
    ?assertEqual(
        {error, <<"request body must be a JSON object">>},
        books_validate:validate(null)
    ),
    ?assertEqual(
        {error, <<"request body must be a JSON object">>},
        books_validate:validate(42)
    ).