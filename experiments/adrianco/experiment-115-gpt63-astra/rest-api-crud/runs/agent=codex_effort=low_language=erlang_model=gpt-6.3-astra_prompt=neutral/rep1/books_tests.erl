-module(books_tests).
-include_lib("eunit/include/eunit.hrl").

api_test_() ->
    {setup,fun setup/0,fun cleanup/1,fun({_,URL,_}) ->
        [?_assertEqual({200,#{<<"status">> => <<"ok">>}},request(get,URL++"/health")),
         ?_test(validation(URL++"/books")),
         ?_test(crud(URL++"/books")),
         ?_test(filter(URL++"/books"))]
    end}.

setup() ->
    application:ensure_all_started(inets),
    File = "test-" ++ integer_to_list(erlang:system_time(nanosecond)) ++ ".dets",
    start(File).

-ifdef(HTTP).
start(File) ->
    {ok,P} = books:start_link(0,File),
    {P,"http://127.0.0.1:" ++ integer_to_list(gen_server:call(P,port)),File}.
cleanup({P,_,File}) ->
    gen_server:stop(P),
    ok = file:delete(File).


request(M,U,Data) ->
    Req = case Data of
        undefined -> {U,[]};
        _ -> {U,[],"application/json",iolist_to_binary(json:encode(Data))}
    end,
    {ok,{{_,Code,_},_,Body}} = httpc:request(M,Req,[{timeout,3000}],[{body_format,binary}]),
    {Code,json:decode(Body)}.

-else.
start(File) ->
    {ok,books} = dets:open_file(books,[{file,File}]),
    {books,"",File}.
cleanup({books,_,File}) ->
    ok = dets:close(books),
    ok = file:delete(File).

request(M,U,Data) ->
    URI = uri_string:parse(list_to_binary(U)),
    Q = uri_string:dissect_query(maps:get(query,URI,<<>>)),
    Method = list_to_atom(string:uppercase(atom_to_list(M))),
    Body = case Data of undefined -> <<>>; _ -> iolist_to_binary(json:encode(Data)) end,
    {reply,{Code,Value},_} = books:handle_call({Method,maps:get(path,URI),Q,Body},self(),undefined),
    {Code,json:decode(iolist_to_binary(json:encode(Value)))}.

persistence_test() ->
    State = {_,U,File} = setup(),
    try
        {201,Book} = request(post,U++"/books",#{title => <<"Emma">>,author => <<"Austen">>}),
        ok = dets:close(books),
        start(File),
        {200,[Book]} = request(get,U++"/books")
    after cleanup(State) end.
-endif.

request(M,U) -> request(M,U,undefined).

validation(U) ->
    {400,_} = request(post,U,#{author => <<"A">>}),
    {400,_} = request(post,U,#{title => <<"T">>}),
    {400,_} = request(post,U,#{author => <<" ">>,title => <<"T">>}).

crud(U) ->
    {201,#{<<"id">> := Id}=Book} = request(post,U,#{title => <<"Dune">>,author => <<"Herbert">>,
                                                      year => 1965,isbn => <<"0123">>}),
    Item = U ++ "/" ++ integer_to_list(Id),
    {200,Book} = request(get,Item),
    {400,_} = request(put,Item,#{title => <<>>}),
    Expected = Book#{<<"year">> => 1966},
    {200,Expected} = request(put,Item,#{year => 1966}),
    {200,Expected} = request(get,Item),
    {200,_} = request(delete,Item),
    {404,_} = request(get,Item).

filter(U) ->
    {201,A} = request(post,U,#{title => <<"Dune">>,author => <<"Frank Herbert">>}),
    {201,B} = request(post,U,#{title => <<"Emma">>,author => <<"Austen">>}),
    {200,[A,B]} = request(get,U),
    {200,[A]} = request(get,U++"?author=Frank%20Herbert").
