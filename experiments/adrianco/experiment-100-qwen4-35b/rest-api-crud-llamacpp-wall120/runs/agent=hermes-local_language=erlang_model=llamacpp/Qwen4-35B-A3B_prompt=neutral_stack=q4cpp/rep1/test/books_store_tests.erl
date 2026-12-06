-module(books_store_tests).

%% Unit/integration tests for the Mnesia-backed storage layer.
%%
%% Each test group bootstraps storage into a fresh temporary Mnesia
%% directory (unless Mnesia is already running on this node, in which
%% case the running instance is reused and cleared between tests).

-include_lib("eunit/include/eunit.hrl").

store_test_() ->
    {setup,
        fun setup/0,
        fun(_Setup) -> ok end,
        [
            {"create assigns sequential ids", fun create_sequential_ids/0},
            {"get returns the created book", fun get_created/0},
            {"get of unknown id returns error", fun get_unknown/0},
            {"all returns books sorted by id", fun all_sorted/0},
            {"filter_by_author matches case-insensitively on substrings", fun filter_author/0},
            {"update replaces all mutable fields", fun update_replaces/0},
            {"update of unknown book returns not_found", fun update_unknown/0},
            {"delete removes the book", fun delete_removes/0},
            {"delete of unknown book returns not_found", fun delete_unknown/0},
            {"to_map renders missing year and isbn as null", fun to_map_nulls/0},
            {"deleted ids are not reused", fun no_id_reuse_after_delete/0}
        ]}.

setup() ->
    case application:load(books) of
        ok ->
            ok;
        {error, {already_loaded, books}} ->
            ok
    end,
    Dir = filename:join(tmp_dir(), "books_store_tests_" ++ integer_to_list(erlang:unique_integer([monotonic, positive]))),
    ok = application:set_env(books, mnesia_dir, Dir),
    ok = books_store:init().

%% Base temporary directory for test fixtures.
tmp_dir() ->
    case os:getenv("TMPDIR") of
        false ->
            "/tmp";
        "" ->
            "/tmp";
        Dir ->
            Dir
    end.

%% -- Tests ----------------------------------------------------------------------------------------------------------

create_sequential_ids() ->
    ok = books_store:clear(),
    {ok, B1} = books_store:create(fields(<<"Dune">>, <<"Frank Herbert">>)),
    {ok, B2} = books_store:create(fields(<<"Solaris">>, <<"Stanislaw Lem">>)),
    ?assertEqual(1, id_of(B1)),
    ?assertEqual(2, id_of(B2)).

get_created() ->
    ok = books_store:clear(),
    {ok, Created} = books_store:create(fields(<<"Dune">>, <<"Frank Herbert">>, 1965, <<"978-0441013593">>)),
    {ok, Found} = books_store:get(id_of(Created)),
    Map = books_store:to_map(Found),
    ?assertEqual(<<"Dune">>, maps:get(<<"title">>, Map)),
    ?assertEqual(<<"Frank Herbert">>, maps:get(<<"author">>, Map)),
    ?assertEqual(1965, maps:get(<<"year">>, Map)),
    ?assertEqual(<<"978-0441013593">>, maps:get(<<"isbn">>, Map)).

get_unknown() ->
    ok = books_store:clear(),
    ?assertEqual(error, books_store:get(424242)).

all_sorted() ->
    ok = books_store:clear(),
    {ok, B1} = books_store:create(fields(<<"A">>, <<"Auth One">>)),
    {ok, B2} = books_store:create(fields(<<"B">>, <<"Auth Two">>)),
    {ok, B3} = books_store:create(fields(<<"C">>, <<"Auth Three">>)),
    Ids = [id_of(B) || B <- books_store:all()],
    ?assertEqual([id_of(B1), id_of(B2), id_of(B3)], Ids).

filter_author() ->
    ok = books_store:clear(),
    {ok, _} = books_store:create(fields(<<"Dune">>, <<"Frank Herbert">>)),
    {ok, _} = books_store:create(fields(<<"Dune Messiah">>, <<"frank herbert">>)),
    {ok, _} = books_store:create(fields(<<"Solaris">>, <<"Stanislaw Lem">>)),
    ?assertEqual(2, length(books_store:filter_by_author(<<"FRANK">>))),
    ?assertEqual(2, length(books_store:filter_by_author(<<"herbert">>))),
    ?assertEqual(1, length(books_store:filter_by_author(<<"Stanislaw">>))),
    ?assertEqual([], books_store:filter_by_author(<<"nobody">>)),
    ?assertEqual(3, length(books_store:filter_by_author(<<>>))).

update_replaces() ->
    ok = books_store:clear(),
    {ok, Created} = books_store:create(fields(<<"Old">>, <<"Old Author">>, 2000, <<"old-isbn">>)),
    Id = id_of(Created),
    {ok, Updated} = books_store:update(Id, fields(<<"New">>, <<"New Author">>, 2024, <<"new-isbn">>)),
    Map = books_store:to_map(Updated),
    ?assertEqual(Id, maps:get(<<"id">>, Map)),
    ?assertEqual(<<"New">>, maps:get(<<"title">>, Map)),
    ?assertEqual(<<"New Author">>, maps:get(<<"author">>, Map)),
    ?assertEqual(2024, maps:get(<<"year">>, Map)),
    ?assertEqual(<<"new-isbn">>, maps:get(<<"isbn">>, Map)),
    %% and it persisted
    {ok, Found} = books_store:get(Id),
    ?assertEqual(<<"New">>, maps:get(<<"title">>, books_store:to_map(Found))),
    %% fields omitted from the update are reset to null
    {ok, Partial} = books_store:update(Id, #{title => <<"Only Title">>, author => <<"Only Author">>}),
    PMap = books_store:to_map(Partial),
    ?assertEqual(null, maps:get(<<"year">>, PMap)),
    ?assertEqual(null, maps:get(<<"isbn">>, PMap)).

update_unknown() ->
    ok = books_store:clear(),
    ?assertEqual({error, not_found}, books_store:update(987654, fields(<<"T">>, <<"A">>))).

delete_removes() ->
    ok = books_store:clear(),
    {ok, Created} = books_store:create(fields(<<"Dune">>, <<"Frank Herbert">>)),
    Id = id_of(Created),
    ?assertEqual(ok, books_store:delete(Id)),
    ?assertEqual(error, books_store:get(Id)),
    ?assertEqual([], books_store:all()).

delete_unknown() ->
    ok = books_store:clear(),
    ?assertEqual({error, not_found}, books_store:delete(987654)).

to_map_nulls() ->
    ok = books_store:clear(),
    {ok, Book} = books_store:create(fields(<<"T">>, <<"A">>)),
    Map = books_store:to_map(Book),
    ?assertEqual(null, maps:get(<<"year">>, Map)),
    ?assertEqual(null, maps:get(<<"isbn">>, Map)),
    ?assertEqual(<<"T">>, maps:get(<<"title">>, Map)).

no_id_reuse_after_delete() ->
    ok = books_store:clear(),
    {ok, C1} = books_store:create(fields(<<"C1">>, <<"A">>)),
    {ok, _C2} = books_store:create(fields(<<"C2">>, <<"A">>)),
    Id1 = id_of(C1),
    ok = books_store:delete(Id1),
    {ok, C3} = books_store:create(fields(<<"C3">>, <<"A">>)),
    Id3 = id_of(C3),
    %% Deleting a book must not cause its id to be handed out again.
    ?assertNotEqual(Id1, Id3),
    ?assert(Id3 > Id1).

%% -- Helpers --------------------------------------------------------------------------------------------------------

fields(Title, Author) ->
    fields(Title, Author, undefined, undefined).

fields(Title, Author, Year, Isbn) ->
    #{title => Title, author => Author, year => Year, isbn => Isbn}.

id_of(Book) ->
    maps:get(<<"id">>, books_store:to_map(Book)).