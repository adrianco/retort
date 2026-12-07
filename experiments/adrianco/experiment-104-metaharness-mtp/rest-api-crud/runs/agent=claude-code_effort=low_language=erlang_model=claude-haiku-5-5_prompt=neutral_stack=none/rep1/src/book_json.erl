%% Small helpers for JSON request/response handling.
-module(book_json).

-export([reply/3, fail/3, read_object/1]).

reply(Status, Body, Req) ->
    cowboy_req:reply(Status, #{<<"content-type">> => <<"application/json">>},
                     json:encode(Body), Req).

fail(Status, Messages, Req) when is_list(Messages) ->
    reply(Status, #{<<"errors">> => Messages}, Req);
fail(Status, Message, Req) ->
    fail(Status, [Message], Req).

%% Reads and decodes the request body. Returns {ok, Term, Req} | {error, Req}.
read_object(Req0) ->
    {Body, Req} = read_all(Req0, <<>>),
    try json:decode(Body) of
        Term -> {ok, Term, Req}
    catch
        error:_ -> {error, Req}
    end.

read_all(Req0, Acc) ->
    case cowboy_req:read_body(Req0) of
        {ok, Data, Req} -> {<<Acc/binary, Data/binary>>, Req};
        {more, Data, Req} -> read_all(Req, <<Acc/binary, Data/binary>>)
    end.
