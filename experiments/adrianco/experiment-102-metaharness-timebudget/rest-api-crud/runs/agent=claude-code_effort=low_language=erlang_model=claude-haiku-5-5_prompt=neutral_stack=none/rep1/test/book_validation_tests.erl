-module(book_validation_tests).
-include_lib("eunit/include/eunit.hrl").

valid_payload_test() ->
    {ok, Attrs} = book_validation:validate(#{<<"title">> => <<"  Dune ">>,
                                             <<"author">> => <<"Frank Herbert">>,
                                             <<"year">> => 1965,
                                             <<"isbn">> => <<"978-0-441-17271-9">>}),
    ?assertEqual(<<"Dune">>, maps:get(title, Attrs)),
    ?assertEqual(1965, maps:get(year, Attrs)),
    ?assertEqual(<<"9780441172719">>, maps:get(isbn, Attrs)).

optional_fields_default_to_undefined_test() ->
    {ok, Attrs} = book_validation:validate(#{<<"title">> => <<"T">>,
                                             <<"author">> => <<"A">>,
                                             <<"year">> => null}),
    ?assertEqual(undefined, maps:get(year, Attrs)),
    ?assertEqual(undefined, maps:get(isbn, Attrs)).

missing_title_and_author_are_reported_test() ->
    {error, Errors} = book_validation:validate(#{}),
    ?assertEqual([<<"title is required">>, <<"author is required">>], Errors).

blank_title_is_rejected_test() ->
    {error, Errors} = book_validation:validate(#{<<"title">> => <<"   ">>,
                                                 <<"author">> => <<"A">>}),
    ?assertEqual([<<"title is required">>], Errors).

bad_types_are_rejected_test() ->
    {error, Errors} = book_validation:validate(#{<<"title">> => 42,
                                                 <<"author">> => <<"A">>,
                                                 <<"year">> => <<"1999">>,
                                                 <<"isbn">> => <<"123">>}),
    ?assertEqual([<<"title must be a string">>,
                  <<"year must be an integer between 0 and 9999">>,
                  <<"isbn must be a valid ISBN-10 or ISBN-13">>], Errors).

non_object_body_is_rejected_test() ->
    ?assertMatch({error, [_]}, book_validation:validate([1, 2, 3])).
