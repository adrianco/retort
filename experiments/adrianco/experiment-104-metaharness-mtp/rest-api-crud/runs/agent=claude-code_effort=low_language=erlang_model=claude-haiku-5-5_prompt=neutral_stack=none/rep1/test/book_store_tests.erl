-module(book_store_tests).
-include_lib("eunit/include/eunit.hrl").

store_test_() ->
    {setup,
     fun() -> ok = ensure_started(), book_test_util:start_store() end,
     fun(Path) -> book_test_util:stop_store(Path) end,
     fun(_) ->
         [?_test(crud_roundtrip()),
          ?_test(list_filters_by_author_case_insensitively()),
          ?_test(get_missing_returns_not_found())]
     end}.

ensure_started() ->
    {ok, _} = application:ensure_all_started(esqlite),
    ok.

attrs(Title, Author) ->
    #{title => Title, author => Author, year => 2000, isbn => null}.

crud_roundtrip() ->
    {ok, Book} = book_store:create(attrs(<<"Title A">>, <<"Ann">>)),
    Id = maps:get(<<"id">>, Book),
    ?assertEqual(#{<<"id">> => Id, <<"title">> => <<"Title A">>,
                   <<"author">> => <<"Ann">>, <<"year">> => 2000,
                   <<"isbn">> => null}, Book),
    ?assertEqual({ok, Book}, book_store:get(Id)),
    {ok, Updated} = book_store:update(Id, attrs(<<"Title B">>, <<"Bob">>)),
    ?assertEqual(<<"Title B">>, maps:get(<<"title">>, Updated)),
    ?assertEqual(ok, book_store:delete(Id)),
    ?assertEqual(not_found, book_store:get(Id)),
    ?assertEqual(not_found, book_store:delete(Id)),
    ?assertEqual(not_found, book_store:update(Id, attrs(<<"x">>, <<"y">>))).

list_filters_by_author_case_insensitively() ->
    {ok, _} = book_store:create(attrs(<<"L1">>, <<"Zed">>)),
    {ok, _} = book_store:create(attrs(<<"L2">>, <<"zed">>)),
    {ok, _} = book_store:create(attrs(<<"L3">>, <<"Other">>)),
    All = book_store:list(undefined),
    ?assert(length(All) >= 3),
    Zed = book_store:list(<<"ZED">>),
    ?assertEqual([<<"L1">>, <<"L2">>],
                 [maps:get(<<"title">>, B) || B <- Zed]).

get_missing_returns_not_found() ->
    ?assertEqual(not_found, book_store:get(999999)).
