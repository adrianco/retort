-module(books_store_tests).

-include_lib("eunit/include/eunit.hrl").

%% Unit tests for the Mnesia-backed store: validation rules, CRUD,
%% author filtering, and ID allocation.

store_test_() ->
    {setup,
     fun setup/0,
     fun(_Setup) -> ok end,
     {with,
      [fun creates_books_with_sequential_ids/1,
       fun validates_required_fields/1,
       fun validates_optional_fields/1,
       fun lists_books_sorted_by_id/1,
       fun filters_by_author_case_insensitively/1,
       fun updates_existing_book/1,
       fun deletes_book/1]}}.

setup() ->
    Dir = filename:join([tmp_dir(), "books_store_test_mnesia"]),
    ok = books_store:init(Dir),
    ok.

tmp_dir() ->
    case os:getenv("TMPDIR") of
        false -> "/tmp";
        Dir -> Dir
    end.

%% ---- tests ------------------------------------------------------------

creates_books_with_sequential_ids(_Setup) ->
    ok = books_store:reset(),
    {ok, Book1} = books_store:create_book(#{<<"title">> => <<"Dune">>,
                                            <<"author">> => <<"Frank Herbert">>}),
    ?assertEqual(1, maps:get(<<"id">>, Book1)),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, Book1)),
    ?assertEqual(null, maps:get(<<"year">>, Book1)),
    ?assertEqual(null, maps:get(<<"isbn">>, Book1)),
    {ok, Book2} = books_store:create_book(#{<<"title">> => <<"Neuromancer">>,
                                            <<"author">> => <<"William Gibson">>}),
    ?assertEqual(2, maps:get(<<"id">>, Book2)),
    {ok, Fetched} = books_store:get_book(2),
    ?assertEqual(Book2, Fetched),
    ?assertMatch({error, not_found}, books_store:get_book(3)).

validates_required_fields(_Setup) ->
    ?assertMatch({error, <<"title is required">>}, books_store:create_book(#{})),
    ?assertMatch({error, <<"title is required">>},
                 books_store:create_book(#{<<"author">> => <<"Somebody">>})),
    ?assertMatch({error, <<"author is required">>},
                 books_store:create_book(#{<<"title">> => <<"Somebody">>})),
    ?assertMatch({error, <<"title is required">>},
                 books_store:create_book(#{<<"title">> => <<"   ">>,
                                           <<"author">> => <<"Somebody">>})),
    ?assertMatch({error, <<"author is required">>},
                 books_store:create_book(#{<<"title">> => <<"Somebody">>,
                                           <<"author">> => null})),
    ?assertMatch({error, <<"author is required">>},
                 books_store:create_book(#{<<"title">> => <<"Somebody">>,
                                           <<"author">> => 42})),
    ?assertMatch({error, _}, books_store:validate(not_a_map)).

validates_optional_fields(_Setup) ->
    ok = books_store:reset(),
    {ok, Book} = books_store:create_book(#{<<"title">> => <<"Snow Crash">>,
                                           <<"author">> => <<"Neal Stephenson">>,
                                           <<"year">> => 1992,
                                           <<"isbn">> => <<"9780553380958">>}),
    ?assertEqual(1992, maps:get(<<"year">>, Book)),
    ?assertEqual(<<"9780553380958">>, maps:get(<<"isbn">>, Book)),
    %% numeric strings are accepted for year
    {ok, Book2} = books_store:create_book(#{<<"title">> => <<"A">>,
                                            <<"author">> => <<"B">>,
                                            <<"year">> => <<"2001">>}),
    ?assertEqual(2001, maps:get(<<"year">>, Book2)),
    ?assertMatch({error, <<"year must be an integer">>},
                 books_store:create_book(#{<<"title">> => <<"A">>,
                                           <<"author">> => <<"B">>,
                                           <<"year">> => <<"abc">>})),
    %% explicit JSON nulls behave like missing fields
    {ok, Book3} = books_store:create_book(#{<<"title">> => <<"A">>,
                                            <<"author">> => <<"B">>,
                                            <<"year">> => null,
                                            <<"isbn">> => null}),
    ?assertEqual(null, maps:get(<<"year">>, Book3)),
    ?assertEqual(null, maps:get(<<"isbn">>, Book3)).

lists_books_sorted_by_id(_Setup) ->
    ok = books_store:reset(),
    {ok, _} = books_store:create_book(#{<<"title">> => <<"Second">>,
                                        <<"author">> => <<"Z">>}),
    {ok, _} = books_store:create_book(#{<<"title">> => <<"First">>,
                                        <<"author">> => <<"A">>}),
    Books = books_store:list_books(),
    ?assertEqual([<<"Second">>, <<"First">>],
                 [maps:get(<<"title">>, B) || B <- Books]).

filters_by_author_case_insensitively(_Setup) ->
    ok = books_store:reset(),
    {ok, _} = books_store:create_book(#{<<"title">> => <<"Neuromancer">>,
                                        <<"author">> => <<"William Gibson">>}),
    {ok, _} = books_store:create_book(#{<<"title">> => <<"Pattern Recognition">>,
                                        <<"author">> => <<"William Gibson">>}),
    {ok, _} = books_store:create_book(#{<<"title">> => <<"American Gods">>,
                                        <<"author">> => <<"Neil Gaiman">>}),
    ?assertEqual(2, length(books_store:list_books(<<"gibson">>))),
    ?assertEqual(2, length(books_store:list_books(<<"WILLIAM">>))),
    ?assertEqual(1, length(books_store:list_books(<<"neil gaiman">>))),
    ?assertEqual(3, length(books_store:list_books(<<>>))),
    ?assertEqual(0, length(books_store:list_books(<<"nobody">>))).

updates_existing_book(_Setup) ->
    ok = books_store:reset(),
    {ok, Book} = books_store:create_book(#{<<"title">> => <<"Old Title">>,
                                           <<"author">> => <<"Old Author">>}),
    Id = maps:get(<<"id">>, Book),
    {ok, Updated} = books_store:update_book(Id, #{<<"title">> => <<"New Title">>,
                                                  <<"author">> => <<"New Author">>,
                                                  <<"year">> => 2020}),
    ?assertEqual(Id, maps:get(<<"id">>, Updated)),
    ?assertEqual(<<"New Title">>, maps:get(<<"title">>, Updated)),
    {ok, Fetched} = books_store:get_book(Id),
    ?assertEqual(<<"New Author">>, maps:get(<<"author">>, Fetched)),
    ?assertEqual(2020, maps:get(<<"year">>, Fetched)),
    ?assertMatch({error, not_found},
                 books_store:update_book(9999, #{<<"title">> => <<"X">>,
                                                 <<"author">> => <<"Y">>})),
    ?assertMatch({error, <<"title is required">>},
                 books_store:update_book(Id, #{<<"author">> => <<"Y">>})).

deletes_book(_Setup) ->
    ok = books_store:reset(),
    {ok, Book} = books_store:create_book(#{<<"title">> => <<"Temp">>,
                                           <<"author">> => <<"Auth">>}),
    Id = maps:get(<<"id">>, Book),
    ok = books_store:delete_book(Id),
    ?assertMatch({error, not_found}, books_store:get_book(Id)),
    ?assertMatch({error, not_found}, books_store:delete_book(Id)),
    ?assertEqual(0, length(books_store:list_books())).