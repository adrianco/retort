%%% End-to-end tests: start the real application on an ephemeral port with an
%%% in-memory SQLite database and exercise every endpoint over HTTP.
-module(book_api_integration_tests).
-include_lib("eunit/include/eunit.hrl").

api_test_() ->
    {setup,
     fun setup/0,
     fun cleanup/1,
     fun(Base) ->
         [
          {"health check reports ok", fun() -> health(Base) end},
          {"create, fetch, update and delete a book", fun() -> crud(Base) end},
          {"list filters by author", fun() -> author_filter(Base) end},
          {"validation errors return 422 and malformed JSON returns 400",
           fun() -> validation(Base) end},
          {"unknown ids return 404 and bad methods return 405",
           fun() -> not_found_and_methods(Base) end}
         ]
     end}.

setup() ->
    {ok, _} = application:ensure_all_started(inets),
    application:load(book_api),
    application:set_env(book_api, database, ":memory:"),
    application:set_env(book_api, port, 0),
    {ok, _} = application:ensure_all_started(book_api),
    Port = ranch:get_port(book_http),
    "http://localhost:" ++ integer_to_list(Port).

cleanup(_) ->
    ok = application:stop(book_api).

health(Base) ->
    {{_, 200, _}, _, Body} = request(get, Base ++ "/health", none),
    ?assertEqual(#{<<"status">> => <<"ok">>, <<"database">> => <<"ok">>},
                 json:decode(Body)).

crud(Base) ->
    Payload = #{<<"title">> => <<"The Pragmatic Programmer">>,
                <<"author">> => <<"Hunt & Thomas">>,
                <<"year">> => 1999,
                <<"isbn">> => <<"0-201-61622-X">>},
    {{_, 201, _}, Hdrs, Created} = request(post, Base ++ "/books", Payload),
    #{<<"id">> := Id} = Book = json:decode(Created),
    ?assertEqual(<<"The Pragmatic Programmer">>, maps:get(<<"title">>, Book)),
    ?assertEqual("/books/" ++ integer_to_list(Id),
                 proplists:get_value("location", Hdrs)),
    Url = Base ++ "/books/" ++ integer_to_list(Id),

    {{_, 200, _}, _, Fetched} = request(get, Url, none),
    ?assertEqual(Book, json:decode(Fetched)),

    Updated = Payload#{<<"title">> => <<"Pragmatic Programmer, 2nd ed.">>,
                       <<"year">> => null, <<"isbn">> => null},
    {{_, 200, _}, _, UpBody} = request(put, Url, Updated),
    UpJson = json:decode(UpBody),
    ?assertEqual(<<"Pragmatic Programmer, 2nd ed.">>, maps:get(<<"title">>, UpJson)),
    ?assertEqual(null, maps:get(<<"year">>, UpJson)),
    ?assertEqual(Id, maps:get(<<"id">>, UpJson)),

    {{_, 204, _}, _, _} = request(delete, Url, none),
    {{_, 404, _}, _, _} = request(get, Url, none),
    {{_, 404, _}, _, _} = request(delete, Url, none).

author_filter(Base) ->
    Create = fun(Title, Author) ->
                 {{_, 201, _}, _, _} = request(post, Base ++ "/books",
                                               #{<<"title">> => Title,
                                                 <<"author">> => Author})
             end,
    Create(<<"Filter A1">>, <<"Filter Author">>),
    Create(<<"Filter A2">>, <<"filter author">>),
    Create(<<"Filter B">>, <<"Someone Else">>),
    {{_, 200, _}, _, Body} = request(get, Base ++ "/books?author=Filter%20Author", none),
    Titles = [maps:get(<<"title">>, B) || B <- json:decode(Body)],
    ?assertEqual([<<"Filter A1">>, <<"Filter A2">>], Titles),
    {{_, 200, _}, _, All} = request(get, Base ++ "/books", none),
    ?assert(length(json:decode(All)) >= 3).

validation(Base) ->
    {{_, 422, _}, _, Body} = request(post, Base ++ "/books",
                                     #{<<"year">> => 2001}),
    ?assertEqual([<<"title is required">>, <<"author is required">>],
                 maps:get(<<"errors">>, json:decode(Body))),
    {{_, 400, _}, _, _} = do(post, Base ++ "/books", <<"{not json">>),
    {{_, 422, _}, _, _} = request(put, Base ++ "/books/1", #{<<"title">> => <<"x">>}).

not_found_and_methods(Base) ->
    {{_, 404, _}, _, _} = request(get, Base ++ "/books/999999", none),
    {{_, 404, _}, _, _} = request(get, Base ++ "/books/abc", none),
    {{_, 405, _}, _, _} = request(patch, Base ++ "/books", #{}),
    {{_, 405, _}, _, _} = request(post, Base ++ "/health", #{}).

%%% HTTP helpers

request(Method, Url, none) ->
    do(Method, Url, none);
request(Method, Url, Map) ->
    do(Method, Url, iolist_to_binary(json:encode(Map))).

do(Method, Url, none) ->
    {ok, Resp} = httpc:request(Method, {Url, []}, [], [{body_format, binary}]),
    Resp;
do(Method, Url, Body) ->
    {ok, Resp} = httpc:request(Method, {Url, [], "application/json", Body},
                               [], [{body_format, binary}]),
    Resp.
