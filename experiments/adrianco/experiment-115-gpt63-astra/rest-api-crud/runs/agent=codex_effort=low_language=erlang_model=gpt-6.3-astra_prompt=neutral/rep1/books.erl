-module(books).
-behaviour(gen_server).
-export([main/0,start_link/2,init/1,handle_call/3,handle_cast/2,handle_info/2,terminate/2]).

main() ->
    {ok,Pid} = start_link(list_to_integer(os:getenv("PORT","8080")), "books.dets"),
    io:format("Listening on port ~p~n",[gen_server:call(Pid,port)]),
    receive stop -> gen_server:stop(Pid) end.

start_link(Port,File) -> gen_server:start_link(?MODULE,{Port,File},[]).

init({Port,File}) ->
    {ok,L} = gen_tcp:listen(Port,[{ip,{127,0,0,1}},binary,{packet,http_bin},{active,false},{reuseaddr,true},
                                  {packet_size,16384},{send_timeout,10000}]),
    {ok,books} = dets:open_file(books,[{file,File}]),
    Server = self(),
    spawn_link(fun() -> accept(L,Server) end),
    {ok,L}.

accept(L,Server) ->
    case gen_tcp:accept(L) of
        {ok,S} ->
            Worker = spawn(fun() -> receive ready -> serve(S,Server) after 10000 -> ok end end),
            ok = gen_tcp:controlling_process(S,Worker),
            Worker ! ready,
            accept(L,Server);
        {error,closed} -> ok
    end.

serve(S,Server) ->
    Response = try
        {ok,{http_request,Method,{abs_path,Target},_}} = gen_tcp:recv(S,0,10000),
        Length = headers(S,undefined,100),
        true = Length >= 0,
        case Length > 1048576 of true -> throw(413); false -> ok end,
        ok = inet:setopts(S,[{packet,raw}]),
        Body = case Length of
            0 -> <<>>;
            _ -> {ok,B} = gen_tcp:recv(S,Length,10000), B
        end,
        URI = uri_string:parse(Target),
        Query = uri_string:dissect_query(maps:get(query,URI,<<>>)),
        true = is_list(Query),
        gen_server:call(Server,{Method,maps:get(path,URI),Query,Body},infinity)
    catch
        throw:413 -> failure(413,<<"Body too large">>);
        exit:_ -> failure(500,<<"Service unavailable">>);
        _:_ -> failure(400,<<"Invalid request">>)
    end,
    {Status,Value} = Response,
    Data = json:encode(Value),
    gen_tcp:send(S,["HTTP/1.1 ",integer_to_list(Status)," ",httpd_util:reason_phrase(Status),
                    "\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: ",
                    integer_to_list(iolist_size(Data)),"\r\n\r\n",Data]),
    gen_tcp:close(S).

headers(S,Len,N) when N > 0 ->
    case gen_tcp:recv(S,0,10000) of
        {ok,http_eoh} when Len =:= undefined -> 0;
        {ok,http_eoh} -> Len;
        {ok,{http_header,_, 'Content-Length',_,V}} ->
            undefined = Len,
            headers(S,binary_to_integer(V),N-1);
        {ok,{http_header,_, 'Transfer-Encoding',_,_}} -> error(unsupported);
        {ok,{http_header,_,_,_,_}} -> headers(S,Len,N-1)
    end.

handle_call(port,_,L) ->
    {ok,P} = inet:port(L),
    {reply,P,L};
handle_call({M,Path,Q,B},_,L) ->
    Reply = try route(M,Path,Q,B)
            catch throw:invalid -> failure(400,<<"Require nonblank title and author, optional integer year and string isbn">>);
                  error:_ -> failure(500,<<"Storage error">>)
            end,
    {reply,Reply,L}.
handle_cast(_,L) -> {noreply,L}.
handle_info(_,L) -> {noreply,L}.
terminate(_,L) -> gen_tcp:close(L), dets:close(books).

route('GET',<<"/health">>,_,_) -> {200,#{status => <<"ok">>}};
route('GET',<<"/books">>,Q,_) ->
    Author = proplists:get_value(<<"author">>,Q,undefined),
    Rows = dets:foldl(fun({Id,#{<<"author">> := A}=Book},Acc)
                            when Author =:= undefined orelse Author =:= A -> [{Id,Book}|Acc];
                         (_,Acc) -> Acc end,[],books),
    {200,[Book || {_,Book} <- lists:sort(Rows)]};
route('POST',<<"/books">>,_,Body) ->
    Fields = validate(Body,#{}),
    Id = case dets:lookup(books,sequence) of [] -> 1; [{sequence,N}] -> N+1 end,
    Book = Fields#{<<"id">> => Id},
    ok = dets:insert(books,[{sequence,Id},{Id,Book}]),
    ok = dets:sync(books),
    {201,Book};
route(_,<<"/books">>,_,_) -> unsupported();
route(M,<<"/books/",Key/binary>>,_,Body) ->
    case try binary_to_integer(Key) catch error:badarg -> invalid end of
        Id when is_integer(Id), Id > 0 ->
            case dets:lookup(books,Id) of
                [] -> missing();
                [{Id,Book}] -> item(M,Id,Book,Body)
            end;
        _ -> missing()
    end;
route(_,_,_,_) -> missing().

item('GET',_,Book,_) -> {200,Book};
item('PUT',Id,Book,Body) ->
    Updated = validate(Body,Book),
    ok = dets:insert(books,{Id,Updated}),
    ok = dets:sync(books),
    {200,Updated};
item('DELETE',Id,_,_) ->
    ok = dets:delete(books,Id),
    ok = dets:sync(books),
    {200,#{deleted => Id}};
item(_,_,_,_) -> unsupported().

validate(Body,Old) ->
    try
        Input = json:decode(Body),
        Fields = maps:with([<<"title">>,<<"author">>,<<"year">>,<<"isbn">>],Input),
        true = map_size(Fields) > 0,
        Book = maps:merge(Old,Fields),
        #{<<"title">> := T,<<"author">> := A} = Book,
        true = is_binary(T) andalso string:trim(T) =/= <<>>,
        true = is_binary(A) andalso string:trim(A) =/= <<>>,
        Year = maps:get(<<"year">>,Book,null),
        ISBN = maps:get(<<"isbn">>,Book,null),
        true = Year =:= null orelse is_integer(Year),
        true = ISBN =:= null orelse is_binary(ISBN),
        Book
    catch _:_ -> throw(invalid) end.

missing() -> failure(404,<<"Not found">>).
unsupported() -> failure(405,<<"Method not allowed">>).
failure(Status,Message) -> {Status,#{error => Message}}.
