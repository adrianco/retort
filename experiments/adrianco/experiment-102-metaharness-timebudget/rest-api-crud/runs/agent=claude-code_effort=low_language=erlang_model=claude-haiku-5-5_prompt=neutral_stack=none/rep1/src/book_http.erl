%%% @doc Shared HTTP helpers: JSON responses, request body decoding and
%%% conversion of stored books to their JSON representation.
-module(book_http).

-export([reply_json/3, reply_error/3, read_json_body/1, book_to_json/1]).

-define(JSON_HEADERS, #{<<"content-type">> => <<"application/json">>}).

reply_json(Status, Body, Req) ->
    cowboy_req:reply(Status, ?JSON_HEADERS, json:encode(Body), Req).

reply_error(Status, Messages, Req) when is_list(Messages) ->
    reply_json(Status, #{<<"errors">> => Messages}, Req);
reply_error(Status, Message, Req) when is_binary(Message) ->
    reply_error(Status, [Message], Req).

%% Reads the full request body and decodes it as JSON. Returns {ok, Term, Req}
%% or {error, Reason, Req} where Reason is a binary message.
read_json_body(Req0) ->
    case read_body(Req0, <<>>) of
        {ok, Body, Req} ->
            try json:decode(Body) of
                Term -> {ok, Term, Req}
            catch
                _:_ -> {error, <<"request body is not valid JSON">>, Req}
            end;
        {error, Req} ->
            {error, <<"could not read request body">>, Req}
    end.

read_body(Req0, Acc) ->
    case cowboy_req:read_body(Req0) of
        {ok, Data, Req} -> {ok, <<Acc/binary, Data/binary>>, Req};
        {more, Data, Req} -> read_body(Req, <<Acc/binary, Data/binary>>);
        {error, _} -> {error, Req0}
    end.

book_to_json(#{id := Id, title := T, author := A, year := Y, isbn := I}) ->
    #{<<"id">> => Id,
      <<"title">> => T,
      <<"author">> => A,
      <<"year">> => undef_to_null(Y),
      <<"isbn">> => undef_to_null(I)}.

undef_to_null(undefined) -> null;
undef_to_null(V) -> V.
