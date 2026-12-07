-module(book_validate_tests).
-include_lib("eunit/include/eunit.hrl").

valid_payload_test() ->
    {ok, Attrs} = book_validate:book(#{<<"title">> => <<"  Dune ">>,
                                       <<"author">> => <<"Frank Herbert">>,
                                       <<"year">> => 1965,
                                       <<"isbn">> => <<"9780441172719">>}),
    ?assertEqual(#{title => <<"Dune">>, author => <<"Frank Herbert">>,
                   year => 1965, isbn => <<"9780441172719">>}, Attrs).

optional_fields_default_to_null_test() ->
    {ok, Attrs} = book_validate:book(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>}),
    ?assertEqual(null, maps:get(year, Attrs)),
    ?assertEqual(null, maps:get(isbn, Attrs)).

missing_title_and_author_test() ->
    {error, Errors} = book_validate:book(#{}),
    ?assertEqual([<<"title is required">>, <<"author is required">>], Errors).

blank_title_rejected_test() ->
    {error, [<<"title must not be empty">>]} =
        book_validate:book(#{<<"title">> => <<"   ">>, <<"author">> => <<"A">>}).

bad_year_rejected_test() ->
    {error, [_]} = book_validate:book(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>,
                                        <<"year">> => <<"1999">>}),
    {error, [_]} = book_validate:book(#{<<"title">> => <<"T">>, <<"author">> => <<"A">>,
                                        <<"year">> => 99999}).

non_object_body_rejected_test() ->
    {error, [_]} = book_validate:book([1, 2, 3]).
